import { Buffer } from 'node:buffer';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';

const TEST_FILE_ID = Buffer.from('IYERISPDF0000001', 'ascii');
const PASSWORD_PADDING = Buffer.from(
  '28bf4e5e4e758a4164004e56fffa01082e2e00b6d0683e802f0ca9fe6453697a',
  'hex'
);

const color = ([red, green, blue]) =>
  [red, green, blue].map((channel) => (channel / 255).toFixed(6)).join(' ');

function rect(components, x, y, width, height) {
  return `q ${color(components)} rg ${x} ${y} ${width} ${height} re f Q\n`;
}

function text(value, x, y, size = 16) {
  const escaped = value.replaceAll('\\', '\\\\').replaceAll('(', '\\(').replaceAll(')', '\\)');
  return `BT /F1 ${size} Tf 1 0 0 1 ${x} ${y} Tm (${escaped}) Tj ET\n`;
}

function standardPages() {
  const red = [229, 57, 53];
  const green = [67, 160, 71];
  const blue = [30, 136, 229];
  const yellow = [253, 216, 53];
  const purple = [126, 87, 194];
  const orange = [251, 140, 0];

  return [
    {
      mediaBox: [0, 0, 400, 300],
      contents: [
        rect(red, 0, 150, 200, 150),
        rect(green, 200, 150, 200, 150),
        rect(blue, 0, 0, 200, 150),
        rect(yellow, 200, 0, 200, 150),
        text('PAGE ONE ANCHOR', 24, 142),
      ].join(''),
    },
    {
      mediaBox: [0, 0, 500, 400],
      cropBox: [50, 60, 450, 360],
      rotation: 90,
      contents: [
        rect(red, 50, 210, 200, 150),
        rect(green, 250, 210, 200, 150),
        rect(blue, 50, 60, 200, 150),
        rect(yellow, 250, 60, 200, 150),
        text('CROP ROTATION ANCHOR', 72, 80),
      ].join(''),
    },
    {
      mediaBox: [0, 0, 500, 650],
      contents: [
        rect(purple, 0, 0, 500, 650),
        rect(orange, 24, 24, 100, 100),
        text('PAGE THREE END', 34, 600, 20),
      ].join(''),
    },
  ];
}

function passwordPadding(password) {
  const bytes = Buffer.from(password, 'binary');
  if (bytes.length >= 32) return bytes.subarray(0, 32);
  return Buffer.concat([bytes, PASSWORD_PADDING.subarray(0, 32 - bytes.length)]);
}

function md5(value) {
  return createHash('md5').update(value).digest();
}

function rc4(key, input) {
  const state = Uint8Array.from({ length: 256 }, (_, index) => index);
  for (let index = 0, j = 0; index < 256; index += 1) {
    j = (j + state[index] + key[index % key.length]) & 0xff;
    [state[index], state[j]] = [state[j], state[index]];
  }
  let i = 0;
  let j = 0;
  const output = Buffer.alloc(input.length);
  for (let index = 0; index < input.length; index += 1) {
    i = (i + 1) & 0xff;
    j = (j + state[i]) & 0xff;
    [state[i], state[j]] = [state[j], state[i]];
    output[index] = input[index] ^ state[(state[i] + state[j]) & 0xff];
  }
  return output;
}

function securityEntries(userPassword, ownerPassword) {
  const ownerKey = md5(passwordPadding(ownerPassword)).subarray(0, 5);
  const owner = rc4(ownerKey, passwordPadding(userPassword));
  const permissions = Buffer.alloc(4);
  permissions.writeInt32LE(-4);
  const fileKey = md5(
    Buffer.concat([passwordPadding(userPassword), owner, permissions, TEST_FILE_ID])
  ).subarray(0, 5);
  const user = Buffer.concat([rc4(fileKey, PASSWORD_PADDING), Buffer.alloc(16)]);
  return { owner, user, permissions, fileKey };
}

function encryptPdfObject(bytes, objectId, fileKey) {
  const objectIdentity = Buffer.alloc(5);
  objectIdentity[0] = objectId & 0xff;
  objectIdentity[1] = (objectId >> 8) & 0xff;
  objectIdentity[2] = (objectId >> 16) & 0xff;
  objectIdentity[3] = 0;
  objectIdentity[4] = 0;
  const objectKey = md5(Buffer.concat([fileKey, objectIdentity])).subarray(0, Math.min(fileKey.length + 5, 16));
  return rc4(objectKey, bytes);
}

function buildPdf(pages, { encrypted = false } = {}) {
  const objects = new Map();
  const pageReferences = [];
  const pageContentBase = 4;
  const securityId = pageContentBase + pages.length * 2;
  const security = encrypted ? securityEntries('fixture-password', 'fixture-owner') : null;

  objects.set(1, Buffer.from('<< /Type /Catalog /Pages 2 0 R >>', 'ascii'));
  objects.set(
    2,
    Buffer.from(
      `<< /Type /Pages /Count ${pages.length} /Kids [${pages
        .map((_, index) => `${pageContentBase + index * 2} 0 R`)
        .join(' ')}] >>`,
      'ascii'
    )
  );
  objects.set(3, Buffer.from('<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>', 'ascii'));

  pages.forEach((page, index) => {
    const pageId = pageContentBase + index * 2;
    const contentId = pageId + 1;
    pageReferences.push(`${pageId} 0 R`);
    const mediaBox = `[${page.mediaBox.join(' ')}]`;
    const cropBox = page.cropBox ? ` /CropBox [${page.cropBox.join(' ')}]` : '';
    const rotation = page.rotation ? ` /Rotate ${page.rotation}` : '';
    objects.set(
      pageId,
      Buffer.from(
        `<< /Type /Page /Parent 2 0 R /MediaBox ${mediaBox}${cropBox}${rotation} /Resources << /Font << /F1 3 0 R >> >> /Contents ${contentId} 0 R >>`,
        'ascii'
      )
    );
    let contents = Buffer.from(page.contents, 'ascii');
    if (encrypted && security) contents = encryptPdfObject(contents, contentId, security.fileKey);
    objects.set(
      contentId,
      Buffer.concat([
        Buffer.from(`<< /Length ${contents.length} >>\nstream\n`, 'ascii'),
        contents,
        Buffer.from('\nendstream', 'ascii'),
      ])
    );
  });

  if (encrypted && security) {
    objects.set(
      securityId,
      Buffer.from(
        `<< /Filter /Standard /V 1 /R 2 /Length 40 /O <${security.owner.toString('hex')}> /U <${security.user.toString('hex')}> /P -4 >>`,
        'ascii'
      )
    );
  }

  const maxObjectId = Math.max(...objects.keys());
  const size = maxObjectId + 1;
  const header = Buffer.from('%PDF-1.4\n%\xE2\xE3\xCF\xD3\n', 'binary');
  const chunks = [header];
  const offsets = Array(size).fill(0);
  let offset = header.length;
  for (let objectId = 1; objectId <= maxObjectId; objectId += 1) {
    const body = objects.get(objectId);
    if (!body) throw new Error(`PDF fixture object ${objectId} is missing`);
    const entry = Buffer.concat([
      Buffer.from(`${objectId} 0 obj\n`, 'ascii'),
      body,
      Buffer.from('\nendobj\n', 'ascii'),
    ]);
    offsets[objectId] = offset;
    chunks.push(entry);
    offset += entry.length;
  }
  const xrefOffset = offset;
  const xrefRows = ['0000000000 65535 f '];
  for (let objectId = 1; objectId <= maxObjectId; objectId += 1) {
    xrefRows.push(`${String(offsets[objectId]).padStart(10, '0')} 00000 n `);
  }
  const trailer = [
    `<< /Size ${size} /Root 1 0 R /ID [<${TEST_FILE_ID.toString('hex')}> <${TEST_FILE_ID.toString('hex')}>]`,
    encrypted ? `/Encrypt ${securityId} 0 R` : '',
    '>>',
  ]
    .filter(Boolean)
    .join(' ');
  chunks.push(
    Buffer.from(
      `xref\n0 ${size}\n${xrefRows.map((row) => `${row}\n`).join('')}trailer\n${trailer}\nstartxref\n${xrefOffset}\n%%EOF\n`,
      'ascii'
    )
  );
  return Buffer.concat(chunks);
}

function slowPage() {
  const colors = [
    [229, 57, 53],
    [67, 160, 71],
    [30, 136, 229],
    [253, 216, 53],
  ];
  const operations = [];
  for (let index = 0; index < 60_000; index += 1) {
    const x = (index * 37) % 2390;
    const y = (index * 71) % 1790;
    operations.push(rect(colors[index & 3], x, y, 6, 6));
  }
  operations.push(text('SLOW PDF CANCEL MARKER', 70, 90, 22));
  return { mediaBox: [0, 0, 2400, 1800], contents: operations.join('') };
}

export function createPdfFixtureFiles(documentsDirectory, { includeSlow = false } = {}) {
  const valid = buildPdf(standardPages());
  const byteLimit = 1024 * 1024;
  const padding = Buffer.alloc(Math.max(0, byteLimit + 1 - valid.length), 0x20);
  const oversizedBytes = Buffer.concat([valid, Buffer.from('\n% byte limit fixture\n', 'ascii'), padding]);
  const hugePage = buildPdf([
    {
      mediaBox: [0, 0, 5000, 4000],
      contents: text('OVERSIZE DIMENSIONS MARKER', 64, 3900, 32),
    },
  ]);
  const locked = buildPdf(standardPages(), { encrypted: true });
  const malformed = Buffer.from('%PDF-1.7\nnot a valid PDF object graph\n%%EOF\n', 'ascii');
  const entries = [
    ['fixture-multipage.pdf', valid],
    ['fixture-malformed.pdf', malformed],
    ['fixture-locked.pdf', locked],
    ['fixture-oversized-bytes.pdf', oversizedBytes],
    ['fixture-huge-dimensions.pdf', hugePage],
    ['after-pdf.txt', Buffer.from('AFTER_PDF_TARGET_MARKER\nThe PDF request must not replace this text.\n')],
  ];
  if (includeSlow) entries.push(['fixture-slow-render.pdf', buildPdf([slowPage()])]);
  const modifiedAt = new Date('2024-02-03T04:05:06.000Z').getTime() / 1000;
  for (const [name, bytes] of entries) {
    const filePath = path.join(documentsDirectory, name);
    fs.writeFileSync(filePath, bytes, { flag: 'wx' });
    fs.utimesSync(filePath, modifiedAt, modifiedAt);
  }
  return Object.fromEntries(entries.map(([name, bytes]) => [name, bytes.length]));
}

const tap = (t, key) => ({ t, type: 'tap', key });
const secondary = (t, key) => ({ t, type: 'secondary-click', key });
const key = (t, name, modifiers = {}) => ({ t, type: 'key', name, ...modifiers });
const drag = (t, keyName, dx, dur = 0.5) => ({ t, type: 'drag', key: keyName, dx, dur });
const scroll = (t, keyName, dy) => ({ t, type: 'scroll', key: keyName, dy, dur: 0.35 });
const done = (t) => ({ t, type: 'mark', name: 'done' });
const primaryModifierName = process.platform === 'darwin' ? 'cmd' : 'ctrl';
const openPreview = (filename) => [
  secondary(0.8, `entry-${filename}`),
  tap(1.2, 'context-preview'),
];
const openQuickLook = (filename) => [
  tap(0.8, `entry-${filename}`),
  key(1.2, ' '),
];
const primaryModifier = process.platform === 'darwin' ? { cmd: true } : { ctrl: true };

export const pdfPreviewFixtureScripts = {
  'browser-pdf-preview-first-page.json': {
    events: [...openPreview('fixture-multipage.pdf'), done(6.0)],
  },
  'browser-pdf-preview-text-selection.json': {
    events: [...openPreview('fixture-multipage.pdf'), drag(4.7, 'preview-pdf-text-span-0', 90), done(7.0)],
  },
  'browser-pdf-preview-keyboard-controls.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.7, 'preview-pdf-viewport'),
      key(5.0, 'Right'),
      key(5.2, '=', primaryModifier),
      key(5.4, '=', primaryModifier),
      key(5.6, '-', primaryModifier),
      done(9.0),
    ],
  },
  'browser-pdf-preview-right-layout-zoom-scroll.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.7, 'preview-pdf-viewport'),
      key(5.0, 'Right'),
      key(5.2, '=', primaryModifier),
      key(5.4, '=', primaryModifier),
      key(5.6, '=', primaryModifier),
      { t: 6.8, type: 'scroll', key: 'preview-pdf-viewport', dx: -80, dy: 0, dur: 0.35 },
      done(9.0),
    ],
  },
  'browser-pdf-preview-keyboard-zoom-scroll.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.7, 'preview-pdf-viewport'),
      key(5.0, 'Right'),
      key(5.2, '=', primaryModifier),
      key(5.4, '=', primaryModifier),
      key(5.6, '-', primaryModifier),
      ...Array.from({ length: 12 }, (_, index) =>
        scroll(7.0 + index * 0.4, 'preview-pdf-viewport', -15)
      ),
      done(12.5),
    ],
  },
  'browser-pdf-preview-rotated-crop.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.7, 'preview-pdf-next'),
      done(8.0),
    ],
  },
  'browser-pdf-preview-navigation-keyboard.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.7, 'preview-pdf-viewport'),
      key(5.0, 'Right'),
      key(5.2, 'Right'),
      key(5.4, 'Right'),
      done(8.5),
    ],
  },
  'browser-pdf-preview-same-file-selection.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.2, 'entry-fixture-multipage.pdf'),
      done(4.24),
    ],
  },
  'browser-pdf-preview-zoom-minimum.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.7, 'preview-pdf-zoom-out'),
      tap(6.2, 'preview-pdf-zoom-out'),
      done(8.0),
    ],
  },
  'browser-pdf-preview-zoom-scroll.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      ...Array.from({ length: 6 }, (_, index) => tap(4.7 + index * 1.5, 'preview-pdf-zoom-in')),
      scroll(14.2, 'preview-pdf-viewport', -800),
      done(16.0),
    ],
  },
  'browser-pdf-preview-fit.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.7, 'preview-pdf-fit'),
      done(7.0),
    ],
  },
  'browser-pdf-preview-malformed.json': {
    events: [...openPreview('fixture-malformed.pdf'), done(6.0)],
  },
  'browser-pdf-preview-locked.json': {
    events: [...openPreview('fixture-locked.pdf'), tap(4.5, 'preview-pdf-open-default'), done(6.0)],
  },
  'browser-pdf-preview-oversized-bytes.json': {
    events: [...openPreview('fixture-oversized-bytes.pdf'), done(6.0)],
  },
  'browser-pdf-preview-oversized-dimensions.json': {
    events: [...openPreview('fixture-huge-dimensions.pdf'), done(6.0)],
  },
  'browser-pdf-preview-stale-switch.json': {
    events: [
      tap(0.8, 'entry-fixture-slow-render.pdf'),
      secondary(1.05, 'entry-fixture-slow-render.pdf'),
      tap(1.3, 'context-preview'),
      tap(1.55, 'entry-after-pdf.txt'),
      done(10.0),
    ],
  },
  'browser-pdf-preview-folder-cancels-slow-render.json': {
    events: [
      tap(0.8, 'entry-fixture-slow-render.pdf'),
      secondary(1.05, 'entry-fixture-slow-render.pdf'),
      tap(1.3, 'context-preview'),
      tap(1.55, 'entry-Project'),
      done(7.0),
    ],
  },
  'browser-pdf-preview-multiple-selection-cancels-slow-render.json': {
    events: [
      tap(0.8, 'entry-fixture-slow-render.pdf'),
      secondary(1.05, 'entry-fixture-slow-render.pdf'),
      tap(1.3, 'context-preview'),
      { t: 1.5, hold: primaryModifierName },
      tap(1.6, 'entry-after-pdf.txt'),
      { t: 1.8, hold: '' },
      done(7.0),
    ],
  },
  'browser-pdf-preview-reopens-after-empty-selection.json': {
    events: [
      tap(0.8, 'entry-fixture-slow-render.pdf'),
      secondary(1.05, 'entry-fixture-slow-render.pdf'),
      tap(1.3, 'context-preview'),
      { t: 1.5, hold: primaryModifierName },
      tap(1.6, 'entry-after-pdf.txt'),
      { t: 1.8, hold: '' },
      tap(2.1, 'entry-fixture-multipage.pdf'),
      done(8.5),
    ],
  },
  'browser-pdf-quicklook-first-page.json': {
    events: [...openQuickLook('fixture-multipage.pdf'), done(6.0)],
  },
  'browser-pdf-quicklook-text-selection.json': {
    events: [...openQuickLook('fixture-multipage.pdf'), drag(4.7, 'quicklook-pdf-text-span-0', 90), done(7.0)],
  },
  'browser-pdf-quicklook-keyboard-controls.json': {
    events: [
      ...openQuickLook('fixture-multipage.pdf'),
      tap(4.7, 'quicklook-pdf-viewport'),
      key(5.0, 'Right'),
      key(5.2, '=', primaryModifier),
      key(5.4, '-', primaryModifier),
      done(9.0),
    ],
  },
  'browser-pdf-quicklook-rotated-crop.json': {
    events: [
      ...openQuickLook('fixture-multipage.pdf'),
      tap(4.7, 'quicklook-pdf-next'),
      done(8.0),
    ],
  },
  'browser-pdf-quicklook-navigation-keyboard.json': {
    events: [
      ...openQuickLook('fixture-multipage.pdf'),
      tap(4.7, 'quicklook-pdf-viewport'),
      key(5.0, 'Right'),
      key(5.2, 'Right'),
      key(5.4, 'Right'),
      done(8.5),
    ],
  },
  'browser-pdf-quicklook-zoom-minimum.json': {
    events: [
      ...openQuickLook('fixture-multipage.pdf'),
      tap(4.7, 'quicklook-pdf-zoom-out'),
      tap(7.2, 'quicklook-pdf-zoom-out'),
      tap(9.7, 'quicklook-pdf-zoom-out'),
      tap(12.2, 'quicklook-pdf-zoom-out'),
      tap(14.7, 'quicklook-pdf-zoom-out'),
      done(17.0),
    ],
  },
  'browser-pdf-quicklook-zoom-scroll.json': {
    events: [
      ...openQuickLook('fixture-multipage.pdf'),
      ...Array.from({ length: 4 }, (_, index) => tap(4.7 + index * 1.9, 'quicklook-pdf-zoom-in')),
      scroll(12.5, 'quicklook-pdf-viewport', -800),
      done(14.0),
    ],
  },
  'browser-pdf-quicklook-fit.json': {
    events: [
      ...openQuickLook('fixture-multipage.pdf'),
      tap(4.7, 'quicklook-pdf-fit'),
      done(7.0),
    ],
  },
  'browser-pdf-quicklook-malformed.json': {
    events: [...openQuickLook('fixture-malformed.pdf'), done(6.0)],
  },
  'browser-pdf-quicklook-locked.json': {
    events: [...openQuickLook('fixture-locked.pdf'), done(6.0)],
  },
  'browser-pdf-quicklook-oversized-bytes.json': {
    events: [...openQuickLook('fixture-oversized-bytes.pdf'), done(6.0)],
  },
  'browser-pdf-quicklook-oversized-dimensions.json': {
    events: [...openQuickLook('fixture-huge-dimensions.pdf'), done(6.0)],
  },
  'browser-pdf-quicklook-stale-dismiss-switch.json': {
    events: [
      ...openQuickLook('fixture-slow-render.pdf'),
      key(1.55, 'Escape'),
      tap(1.9, 'entry-after-pdf.txt'),
      key(2.2, ' '),
      done(10.0),
    ],
  },
  'browser-pdf-preview-quicklook-independent.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.2, 'entry-fixture-multipage.pdf'),
      key(4.7, ' '),
      tap(7.5, 'quicklook-pdf-next'),
      done(9.5),
    ],
  },
  'browser-pdf-preview-restored-after-quicklook.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.2, 'entry-fixture-multipage.pdf'),
      key(4.7, ' '),
      tap(7.5, 'quicklook-pdf-next'),
      tap(8.5, 'quicklook-close'),
      done(10.0),
    ],
  },
  'browser-pdf-right-pane-same-path-quicklook.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.2, 'dual-pane-right-entry-fixture-multipage.pdf'),
      key(4.7, ' '),
      tap(7.5, 'quicklook-pdf-next'),
      done(9.5),
    ],
  },
  'browser-pdf-right-pane-same-path-preserves-preview.json': {
    events: [
      ...openPreview('fixture-multipage.pdf'),
      tap(4.2, 'dual-pane-right-entry-fixture-multipage.pdf'),
      key(4.7, ' '),
      tap(7.5, 'quicklook-pdf-next'),
      tap(8.5, 'quicklook-close'),
      done(10.0),
    ],
  },
};

export function writePdfPreviewFixtureScripts(scriptDirectory) {
  fs.mkdirSync(scriptDirectory, { recursive: true });
  for (const [filename, script] of Object.entries(pdfPreviewFixtureScripts)) {
    fs.writeFileSync(
      path.join(scriptDirectory, filename),
      `${JSON.stringify(script, null, 2)}\n`,
      { flag: 'wx' }
    );
  }
}
