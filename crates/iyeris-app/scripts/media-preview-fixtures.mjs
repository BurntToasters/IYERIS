import { Buffer } from 'node:buffer';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const here = path.dirname(fileURLToPath(import.meta.url));
const videoFixturePath = path.join(here, 'media-fixtures', 'rgbw-tone.mp4');
// Keep this checked-in BT.709-tagged fixture stable; scenarios decode its pinned bytes.
const videoFixtureBytes = fs.readFileSync(videoFixturePath);
const videoFixtureSha256 = createHash('sha256').update(videoFixtureBytes).digest('hex');
const expectedVideoFixtureSha256 =
  '55f2357edeb8f144d738998dbe0a9fde3af59d871919146752f79192adec82ab';
if (videoFixtureSha256 !== expectedVideoFixtureSha256) {
  throw new Error(
    `RGBW media fixture changed: expected ${expectedVideoFixtureSha256}, got ${videoFixtureSha256}`
  );
}

function createToneWav({ durationSeconds = 8, sampleRate = 44_100, frequencyHz = 440 } = {}) {
  const sampleCount = durationSeconds * sampleRate;
  const dataBytes = sampleCount * 2;
  const wav = Buffer.alloc(44 + dataBytes);
  wav.write('RIFF', 0, 'ascii');
  wav.writeUInt32LE(36 + dataBytes, 4);
  wav.write('WAVE', 8, 'ascii');
  wav.write('fmt ', 12, 'ascii');
  wav.writeUInt32LE(16, 16);
  wav.writeUInt16LE(1, 20);
  wav.writeUInt16LE(1, 22);
  wav.writeUInt32LE(sampleRate, 24);
  wav.writeUInt32LE(sampleRate * 2, 28);
  wav.writeUInt16LE(2, 32);
  wav.writeUInt16LE(16, 34);
  wav.write('data', 36, 'ascii');
  wav.writeUInt32LE(dataBytes, 40);
  for (let sample = 0; sample < sampleCount; sample += 1) {
    const tone = Math.sin((2 * Math.PI * frequencyHz * sample) / sampleRate) * 0.16;
    wav.writeInt16LE(Math.round(tone * 32767), 44 + sample * 2);
  }
  return wav;
}

function writeFileExclusive(filePath, contents) {
  fs.writeFileSync(filePath, contents, { flag: 'wx' });
}

function writeOversizedFile(filePath, validPrefix, byteLimit) {
  const size = byteLimit + 1;
  const contents = Buffer.alloc(size);
  validPrefix.copy(contents, 0, 0, Math.min(validPrefix.length, size));
  writeFileExclusive(filePath, contents);
}

const tap = (t, key) => ({ t, type: 'tap', key });
const secondary = (t, key) => ({ t, type: 'secondary-click', key });
const press = (t, name) => ({ t, type: 'key', name });
const done = (t) => ({ t, type: 'mark', name: 'done' });
const openPreview = (filename, t = 0.9) => [
  secondary(t, `entry-${filename}`),
  tap(t + 0.4, 'context-preview'),
];
const openQuickLook = (filename, t = 0.9) => [
  tap(t, `entry-${filename}`),
  press(t + 0.4, ' '),
];

export const mediaPreviewFixtureScripts = {
  'browser-media-autoplay-default-off.json': {
    events: [
      tap(0.6, 'settings-open'),
      tap(1.0, 'settings-category-appearance'),
      done(2.5),
    ],
  },
  'browser-media-preview-video-default-paused.json': {
    events: [...openPreview('fixture-rgbw-tone.mp4'), done(5.5)],
  },
  'browser-media-preview-video-setting-autoplay.json': {
    events: [
      tap(0.6, 'settings-open'),
      tap(1.0, 'settings-category-appearance'),
      tap(1.8, 'settings-auto-play-videos-toggle'),
      tap(2.2, 'settings-close'),
      ...openPreview('fixture-rgbw-tone.mp4', 2.6),
      tap(4.4, 'preview-media-play-toggle'),
      done(7.0),
    ],
  },
  'browser-media-preview-video-manual-play-pause.json': {
    events: [
      ...openPreview('fixture-rgbw-tone.mp4'),
      tap(2.5, 'preview-media-play-toggle'),
      tap(4.0, 'preview-media-play-toggle'),
      done(6.5),
    ],
  },
  'browser-media-preview-video-seek-controls.json': {
    events: [
      ...openPreview('fixture-rgbw-tone.mp4'),
      tap(2.7, 'preview-media-seek'),
      tap(3.5, 'preview-media-mute-toggle'),
      press(3.9, 'Tab'),
      press(4.05, 'Tab'),
      press(4.2, 'ArrowLeft'),
      done(6.0),
    ],
  },
  'browser-media-preview-audio-autoplay-paused.json': {
    events: [...openPreview('fixture-tone.wav'), done(5.5)],
  },
  'browser-media-preview-audio-controls.json': {
    events: [
      ...openPreview('fixture-tone.wav'),
      tap(2.5, 'preview-media-play-toggle'),
      tap(3.2, 'preview-media-seek'),
      tap(3.3, 'preview-media-play-toggle'),
      tap(3.8, 'preview-media-mute-toggle'),
      press(4.1, 'Tab'),
      press(4.25, 'Tab'),
      press(4.4, 'ArrowLeft'),
      done(6.5),
    ],
  },
  'browser-media-preview-audio-playback.json': {
    events: [
      ...openPreview('fixture-tone.wav'),
      tap(2.5, 'preview-media-play-toggle'),
      done(3.8),
    ],
  },
  'browser-media-quicklook-video-default-paused.json': {
    events: [...openQuickLook('fixture-rgbw-tone.mp4'), done(5.5)],
  },
  'browser-media-quicklook-video-autoplay-paused.json': {
    events: [
      ...openQuickLook('fixture-rgbw-tone.mp4'),
      tap(3.0, 'quicklook-media-play-toggle'),
      done(5.5),
    ],
  },
  'browser-media-quicklook-video-controls.json': {
    events: [
      ...openQuickLook('fixture-rgbw-tone.mp4'),
      tap(2.5, 'quicklook-media-play-toggle'),
      tap(3.2, 'quicklook-media-seek'),
      tap(3.4, 'quicklook-media-play-toggle'),
      tap(3.8, 'quicklook-media-mute-toggle'),
      press(4.1, 'Tab'),
      press(4.25, 'Tab'),
      press(4.4, 'ArrowLeft'),
      done(6.0),
    ],
  },
  'browser-media-quicklook-audio-default-paused.json': {
    events: [...openQuickLook('fixture-tone.wav'), done(5.5)],
  },
  'browser-media-quicklook-audio-autoplay-paused.json': {
    events: [
      ...openQuickLook('fixture-tone.wav'),
      tap(3.0, 'quicklook-media-play-toggle'),
      done(5.5),
    ],
  },
  'browser-media-quicklook-audio-controls.json': {
    events: [
      ...openQuickLook('fixture-tone.wav'),
      tap(2.5, 'quicklook-media-play-toggle'),
      tap(3.2, 'quicklook-media-seek'),
      tap(3.3, 'quicklook-media-play-toggle'),
      tap(3.8, 'quicklook-media-mute-toggle'),
      press(4.1, 'Tab'),
      press(4.25, 'Tab'),
      press(4.4, 'ArrowLeft'),
      done(6.5),
    ],
  },
  'browser-media-quicklook-audio-playback.json': {
    events: [
      ...openQuickLook('fixture-tone.wav'),
      tap(2.5, 'quicklook-media-play-toggle'),
      done(3.8),
    ],
  },
  'browser-media-preview-video-stale-switch.json': {
    events: [
      ...openPreview('fixture-rgbw-tone.mp4'),
      tap(2.5, 'preview-media-play-toggle'),
      tap(3.1, 'entry-after-media.txt'),
      done(5.0),
    ],
  },
  'browser-media-quicklook-close-switch.json': {
    events: [
      ...openQuickLook('fixture-rgbw-tone.mp4'),
      tap(2.5, 'quicklook-media-play-toggle'),
      press(3.3, 'Escape'),
      tap(4.0, 'entry-after-media.txt'),
      press(4.4, ' '),
      done(6.0),
    ],
  },
  'browser-media-preview-quicklook-isolation.json': {
    events: [
      ...openPreview('fixture-rgbw-tone.mp4'),
      tap(2.6, 'entry-fixture-rgbw-tone.mp4'),
      press(3.0, ' '),
      tap(3.7, 'quicklook-media-play-toggle'),
      press(5.2, 'Escape'),
      done(6.5),
    ],
  },
  'browser-media-preview-malformed-video.json': {
    events: [...openPreview('fixture-malformed.mp4'), done(5.5)],
  },
  'browser-media-quicklook-malformed-video.json': {
    events: [...openQuickLook('fixture-malformed.mp4'), done(5.5)],
  },
  'browser-media-preview-malformed-audio.json': {
    events: [...openPreview('fixture-malformed.wav'), done(5.5)],
  },
  'browser-media-quicklook-malformed-audio.json': {
    events: [...openQuickLook('fixture-malformed.wav'), done(5.5)],
  },
  'browser-media-preview-oversized-video.json': {
    events: [...openPreview('fixture-oversized.mp4'), done(5.5)],
  },
  'browser-media-quicklook-oversized-video.json': {
    events: [...openQuickLook('fixture-oversized.mp4'), done(5.5)],
  },
  'browser-media-preview-oversized-audio.json': {
    events: [...openPreview('fixture-oversized.wav'), done(5.5)],
  },
  'browser-media-quicklook-oversized-audio.json': {
    events: [...openQuickLook('fixture-oversized.wav'), done(5.5)],
  },
  'browser-media-preview-unsupported.json': {
    events: [...openPreview('fixture-unsupported.bin'), done(5.5)],
  },
  'browser-media-quicklook-unsupported.json': {
    events: [...openQuickLook('fixture-unsupported.bin'), done(5.5)],
  },
};

export function createMediaPreviewFixtureFiles(documentsDirectory, fixtureRoot) {
  const wav = createToneWav();
  const malformedMp4 = Buffer.from('not an ISO BMFF video\n', 'ascii');
  const malformedWav = Buffer.from('RIFF\x00\x00\x00\x00WAVEgarbage', 'binary');
  const unsupported = Buffer.from('unsupported media sentinel\n', 'ascii');
  const afterMedia = Buffer.from('AFTER_MEDIA_TARGET_MARKER\nThe media session must be gone.\n');
  const byteLimit = 1024 * 1024;
  const files = [
    ['fixture-rgbw-tone.mp4', videoFixtureBytes],
    ['fixture-tone.wav', wav],
    ['fixture-malformed.mp4', malformedMp4],
    ['fixture-malformed.wav', malformedWav],
    ['fixture-unsupported.bin', unsupported],
    ['after-media.txt', afterMedia],
  ];
  for (const [filename, bytes] of files) {
    writeFileExclusive(path.join(documentsDirectory, filename), bytes);
  }
  writeOversizedFile(path.join(documentsDirectory, 'fixture-oversized.mp4'), videoFixtureBytes, byteLimit);
  writeOversizedFile(path.join(documentsDirectory, 'fixture-oversized.wav'), wav, byteLimit);

  const scriptsDirectory = path.join(fixtureRoot, 'scripts');
  fs.mkdirSync(scriptsDirectory, { recursive: true });
  for (const [filename, script] of Object.entries(mediaPreviewFixtureScripts)) {
    writeFileExclusive(path.join(scriptsDirectory, filename), `${JSON.stringify(script, null, 2)}\n`);
  }
  return {
    videoBytes: videoFixtureBytes.length,
    wavBytes: wav.length,
    oversizedBytes: byteLimit + 1,
    videoSha256: videoFixtureSha256,
    wavDurationSeconds: 8,
    videoNaturalDimensions: [64, 36],
  };
}
