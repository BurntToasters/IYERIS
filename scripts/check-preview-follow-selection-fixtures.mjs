// Failure inventory recorded before changing the fixture generator:
// 1. Any new Preview fixture emits Cmd on Windows/Linux instead of the real primary key.
// 2. The multi-selection hold differs from the shortcut modifier or is not released after the click.
// 3. One platform branch omits the Preview toggle chord or its target interaction.
// 4. Validation touches a repository/user path or leaves fixture data behind.

import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const prepareScript = path.join(root, 'crates/iyeris-app/scripts/prepare-shell-fixture.mjs');
const generatedScripts = [
  'browser-preview-follow-selection-list.json',
  'browser-preview-follow-selection-keyboard.json',
  'browser-preview-follow-selection-grid.json',
  'browser-preview-follow-selection-right-pane.json',
  'browser-preview-follow-selection-column.json',
  'browser-preview-follow-selection-folder.json',
  'browser-preview-follow-selection-multiple.json',
  'browser-preview-toggle-empty.json',
];

for (const platform of ['darwin', 'win32', 'linux']) {
  const fixtureRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'iyeris-follow-selection-platform-'));
  try {
    const prepared = spawnSync(
      process.execPath,
      [prepareScript, fixtureRoot, 'preview-follow-selection-multiple'],
      {
        cwd: root,
        encoding: 'utf8',
        shell: false,
        env: { ...process.env, IYERIS_FIXTURE_PLATFORM_OVERRIDE: platform },
      }
    );
    assert.equal(
      prepared.status,
      0,
      `fixture preparation for ${platform} failed: ${prepared.stderr || prepared.stdout}`
    );
    const primaryKey = platform === 'darwin' ? 'cmd' : 'ctrl';
    const otherKey = primaryKey === 'cmd' ? 'ctrl' : 'cmd';
    for (const filename of generatedScripts) {
      const scriptPath = path.join(fixtureRoot, 'scripts', filename);
      const script = JSON.parse(fs.readFileSync(scriptPath, 'utf8'));
      const events = script.events;
      const toggles = events.filter((event) => event.type === 'key' && event.name === 'p');
      assert.ok(toggles.length > 0, `${filename} must retain its Preview toggle chord`);
      for (const toggle of toggles) {
        assert.equal(toggle[primaryKey], true, `${filename} must use ${primaryKey} on ${platform}`);
        assert.notEqual(
          toggle[otherKey],
          true,
          `${filename} must not use ${otherKey} on ${platform}`
        );
        assert.equal(toggle.shift, true, `${filename} Preview shortcut must include Shift`);
      }

      if (filename === 'browser-preview-follow-selection-multiple.json') {
        const hold = events.find((event) => event.hold === primaryKey);
        const select = events.find(
          (event) => event.type === 'tap' && event.key === 'entry-followup.txt'
        );
        const release = events.find((event) => event.hold === '');
        assert.ok(hold, `${platform} multi-select must hold ${primaryKey}`);
        assert.ok(select, 'fixture must select the second file while the primary modifier is held');
        assert.ok(release, 'fixture must release the held primary modifier');
        assert.ok(
          hold.t < select.t && select.t < release.t,
          'modifier must surround the second click'
        );
        assert.ok(
          release.t - select.t <= 0.25,
          'modifier must be released promptly after the click'
        );
      }
    }
  } finally {
    fs.rmSync(fixtureRoot, { recursive: true, force: true });
  }
}

console.log(
  'Preview follow-selection fixtures use the correct primary modifier on all platform branches.'
);
