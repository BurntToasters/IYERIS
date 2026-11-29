import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

// Failure modes this launcher guards against:
// 1. Fixture preparation writes outside a fresh temporary root or follows a preexisting symlink.
// 2. A missing Home file or v4 profile is presented as a functional review fixture.
// 3. The native process drops the review marker/root and falls through to the live profile.
// 4. A completed review removes its fixture evidence before the user can inspect it.

const markerContents = 'IYERIS_HOME_REVIEW_FIXTURE_V1\n';
const repositoryRoot = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../../..');
const prepareScript = path.join(path.dirname(fileURLToPath(import.meta.url)), 'prepare-shell-fixture.mjs');
const fixtureRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'iyeris-home-review-'));
let fixturePrepared = false;

function requireRegularFile(relativePath) {
  const fullPath = path.join(fixtureRoot, relativePath);
  const stat = fs.lstatSync(fullPath);
  if (!stat.isFile() || stat.isSymbolicLink()) {
    throw new Error(`Expected a regular fixture file at ${fullPath}`);
  }
  return fullPath;
}

try {
  const prepared = spawnSync(process.execPath, [prepareScript, fixtureRoot, 'shell-chrome-home'], {
    cwd: repositoryRoot,
    encoding: 'utf8',
    shell: false,
    stdio: 'inherit',
    windowsHide: true,
  });
  if (prepared.error) throw prepared.error;
  if (prepared.status !== 0) {
    throw new Error(`Home fixture preparation exited with ${prepared.status ?? prepared.signal}`);
  }

  fs.writeFileSync(path.join(fixtureRoot, '.iyeris-review-fixture'), markerContents, {
    flag: 'wx',
  });
  const homeFile = requireRegularFile('isolated-home/Documents/readme.txt');
  const settingsFile = requireRegularFile('profile/settings.v4.json');
  const homeSettingsFile = requireRegularFile('profile/home-settings.v4.json');
  fixturePrepared = true;

  console.log(`Home review fixture: ${fixtureRoot}`);
  console.log(`Real fixture file: ${homeFile}`);
  console.log(`Isolated profile settings: ${settingsFile}`);
  console.log(`Isolated Home settings: ${homeSettingsFile}`);

  const run = spawnSync(
    'cargo',
    [
      'run',
      '--release',
      '--locked',
      '-p',
      'iyeris-app',
      '--',
      '--iyeris-review-fixture',
      '--iyeris-review-root',
      fixtureRoot,
    ],
    {
      cwd: repositoryRoot,
      shell: false,
      stdio: 'inherit',
      windowsHide: true,
    }
  );
  if (run.error) throw run.error;
  if (run.status !== 0) {
    console.error(`Home review window exited with ${run.status ?? run.signal}`);
    process.exitCode = run.status ?? 1;
  }

  console.log(`Review evidence retained at ${fixtureRoot}`);
} catch (error) {
  console.error(`Could not start the IYERIS Home review: ${error.message}`);
  if (!fixturePrepared) {
    fs.rmSync(fixtureRoot, { recursive: true, force: true });
  } else {
    console.error(`Prepared fixture retained at ${fixtureRoot}`);
  }
  process.exitCode = 1;
}
