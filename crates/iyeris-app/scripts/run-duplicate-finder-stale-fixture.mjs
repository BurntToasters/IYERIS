// Fixture mutation failure modes identified before implementing this runner:
// 1. The target path escapes the fixture root or an ancestor/target is a symlink.
// 2. The marker is missing, repeated, or mutation happens before the app opens confirmation.
// 3. The replacement bytes are equal, change file length, or preserve the target file identity.
// 4. Temporary/backup files leak into the fixture or a failed replacement loses the original.
// 5. The app bypasses the isolated fixture Trash flag or exits/hangs without a usable Rune tree.
// 6. Mutation evidence is absent, non-repeatable, or fails to record the exact replacement proof.

import { spawn } from 'node:child_process';
import { Buffer } from 'node:buffer';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { clearTimeout, setTimeout } from 'node:timers';
import { fileURLToPath } from 'node:url';

const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDirectory, '../../..');
const [
  appArgument,
  fixtureRootArgument,
  treeArgument,
  scriptArgument,
  evidenceArgument,
  mutationArgument,
  ...fixtureFlags
] = process.argv.slice(2);
const runTimeoutMs = 120_000;
const maxOutputBytes = 8 * 1024 * 1024;

function validateMutation(fixtureRoot, evidencePath, mutation) {
  const root = path.resolve(fixtureRoot);
  const rootStats = fs.lstatSync(root);
  if (!rootStats.isDirectory() || rootStats.isSymbolicLink()) {
    throw new Error('Duplicate stale fixture root must be a real directory');
  }
  const realRoot = fs.realpathSync(root);
  let current = root;
  for (const segment of ['isolated-home', 'Documents', 'duplicate-set']) {
    current = path.join(current, segment);
    const stats = fs.lstatSync(current);
    if (!stats.isDirectory() || stats.isSymbolicLink()) {
      throw new Error(`Duplicate stale fixture ancestor must be a real directory: ${segment}`);
    }
    const realCurrent = fs.realpathSync(current);
    const relative = path.relative(realRoot, realCurrent);
    if (
      !relative ||
      relative === '..' ||
      relative.startsWith(`..${path.sep}`) ||
      path.isAbsolute(relative)
    ) {
      throw new Error(`Duplicate stale fixture ancestor escaped its root: ${segment}`);
    }
  }

  if (
    !mutation ||
    typeof mutation.path !== 'string' ||
    typeof mutation.contents !== 'string' ||
    typeof mutation.marker !== 'string' ||
    !mutation.marker.startsWith('duplicate-stale-')
  ) {
    throw new Error('Duplicate stale fixture mutation is invalid');
  }
  const relativePath = mutation.path.split('/').join(path.sep);
  const target = path.resolve(root, relativePath);
  const relativeTarget = path.relative(root, target);
  if (
    relativeTarget === '..' ||
    relativeTarget.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relativeTarget) ||
    path.dirname(target) !== current ||
    path.dirname(path.resolve(evidencePath)) !== path.dirname(path.resolve(treeArgument))
  ) {
    throw new Error('Duplicate stale target/evidence path must remain within its fixture/output roots');
  }
  const targetStats = fs.lstatSync(target);
  if (!targetStats.isFile() || targetStats.isSymbolicLink()) {
    throw new Error('Duplicate stale target must be an existing regular fixture file');
  }
  const originalBytes = fs.readFileSync(target);
  const replacementBytes = Buffer.from(mutation.contents);
  if (originalBytes.equals(replacementBytes)) {
    throw new Error('Duplicate stale replacement bytes must differ from the scanned bytes');
  }
  if (originalBytes.length !== replacementBytes.length) {
    throw new Error('Duplicate stale replacement must keep the original file length');
  }
  return { root, target, targetStats, originalBytes, replacementBytes };
}

function replaceKeeper(validated) {
  const { target, targetStats, originalBytes, replacementBytes } = validated;
  const directory = path.dirname(target);
  const token = `${process.pid}-${Date.now()}`;
  const temporaryPath = path.join(directory, `.iyeris-duplicate-replacement-${token}.tmp`);
  const backupPath = path.join(directory, `.iyeris-duplicate-original-${token}.bak`);
  if (fs.existsSync(temporaryPath) || fs.existsSync(backupPath)) {
    throw new Error('Duplicate stale temporary or backup path already exists');
  }
  fs.writeFileSync(temporaryPath, replacementBytes, {
    flag: 'wx',
    mode: targetStats.mode & 0o777,
  });
  try {
    try {
      fs.renameSync(temporaryPath, target);
    } catch (error) {
      if (process.platform !== 'win32' || !['EEXIST', 'EPERM', 'EACCES'].includes(error.code)) {
        throw error;
      }
      fs.renameSync(target, backupPath);
      try {
        fs.renameSync(temporaryPath, target);
        fs.rmSync(backupPath);
      } catch (replacementError) {
        if (!fs.existsSync(target) && fs.existsSync(backupPath)) {
          fs.renameSync(backupPath, target);
        }
        throw replacementError;
      }
    }
  } finally {
    fs.rmSync(temporaryPath, { force: true });
  }

  const replacementStats = fs.lstatSync(target);
  if (!replacementStats.isFile() || replacementStats.isSymbolicLink()) {
    throw new Error('Duplicate stale replacement is not a regular file');
  }
  if (!fs.readFileSync(target).equals(replacementBytes)) {
    throw new Error('Duplicate stale replacement bytes differ from the fixture request');
  }
  const inodeAvailable = targetStats.ino > 0 && replacementStats.ino > 0;
  const sameFileIdentity = inodeAvailable
    ? targetStats.dev === replacementStats.dev && targetStats.ino === replacementStats.ino
    : targetStats.birthtimeMs === replacementStats.birthtimeMs &&
      targetStats.ctimeMs === replacementStats.ctimeMs;
  if (sameFileIdentity) {
    throw new Error('Duplicate stale replacement retained the scanned keeper file identity');
  }
  return {
    bytes: replacementBytes.length,
    originalSha256: createHash('sha256').update(originalBytes).digest('hex'),
    replacementSha256: createHash('sha256').update(replacementBytes).digest('hex'),
    sameFileIdentity,
  };
}

function countMarkers(output, marker) {
  let count = 0;
  let offset = 0;
  while ((offset = output.indexOf(marker, offset)) !== -1) {
    count += 1;
    offset += marker.length;
  }
  return count;
}

async function run() {
  if (
    !appArgument ||
    !fixtureRootArgument ||
    !treeArgument ||
    !scriptArgument ||
    !evidenceArgument ||
    !mutationArgument
  ) {
    throw new Error('Expected app, fixture root, tree, script, evidence, and mutation paths');
  }
  if (!fixtureFlags.includes('--iyeris-fixture-delete')) {
    throw new Error('Duplicate stale fixture requires the isolated fixture Trash hook');
  }
  let mutation;
  try {
    mutation = JSON.parse(mutationArgument);
  } catch (error) {
    throw new Error(`Duplicate stale mutation is invalid JSON: ${error.message}`, { cause: error });
  }
  const appPath = path.resolve(appArgument);
  const fixtureRoot = path.resolve(fixtureRootArgument);
  const treePath = path.resolve(treeArgument);
  const scriptPath = path.resolve(scriptArgument);
  const evidencePath = path.resolve(evidenceArgument);
  const validated = validateMutation(fixtureRoot, evidencePath, mutation);
  const markerText = `rune-mark ${mutation.marker} `;
  const child = spawn(
    appPath,
    [
      '--scene',
      'browser-fixture',
      '--script',
      scriptPath,
      '--realtime',
      '--at',
      'mark:done+0.1',
      '--tree',
      treePath,
      ...fixtureFlags,
      '--iyeris-fixture-root',
      fixtureRoot,
    ],
    {
      cwd: workspaceRoot,
      env: process.env,
      shell: false,
      windowsHide: true,
      stdio: ['ignore', 'pipe', 'pipe'],
    }
  );

  let stdout = '';
  let stderr = '';
  let mutationProof = null;
  let mutationError = null;
  let outputError = null;
  let timedOut = false;
  const timeout = setTimeout(() => {
    timedOut = true;
    child.kill('SIGTERM');
  }, runTimeoutMs);
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  child.stdout.on('data', (chunk) => {
    stdout += chunk;
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      outputError = new Error('Duplicate stale fixture output exceeded its size limit');
      child.kill('SIGTERM');
      return;
    }
    const markerCount = countMarkers(stdout, markerText);
    if (markerCount > 1) {
      mutationError = new Error(`Rune emitted duplicate stale marker more than once: ${mutation.marker}`);
      child.kill('SIGTERM');
      return;
    }
    if (markerCount === 1 && mutationProof === null) {
      try {
        if (child.exitCode !== null) throw new Error('App exited before the stale replacement');
        mutationProof = replaceKeeper(validated);
        fs.writeFileSync(
          evidencePath,
          `${JSON.stringify(
            {
              schema: 1,
              marker: mutation.marker,
              markerCount,
              path: mutation.path,
              contents: mutation.contents,
              sameLength: true,
              sameFileIdentity: mutationProof.sameFileIdentity,
              ...mutationProof,
            },
            null,
            2
          )}\n`,
          { flag: 'wx' }
        );
      } catch (error) {
        mutationError = error;
        child.kill('SIGTERM');
      }
    }
  });
  child.stderr.on('data', (chunk) => {
    stderr += chunk;
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      outputError = new Error('Duplicate stale fixture output exceeded its size limit');
      child.kill('SIGTERM');
    }
  });

  const result = await new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', (code, signal) => resolve({ code, signal }));
  }).finally(() => clearTimeout(timeout));

  process.stdout.write(stdout);
  process.stderr.write(stderr);
  if (outputError) throw outputError;
  if (mutationError) throw mutationError;
  if (timedOut) throw new Error('Duplicate stale fixture timed out');
  if (countMarkers(stdout, markerText) !== 1 || mutationProof === null) {
    throw new Error(`App exited without exactly one ${mutation.marker} replacement marker`);
  }
  if (result.code !== 0 || result.signal !== null) {
    throw new Error(
      `Duplicate stale fixture app exited with ${result.signal ?? result.code ?? 'no exit code'}`
    );
  }
  if (!fs.existsSync(treePath) || fs.statSync(treePath).size === 0) {
    throw new Error('Duplicate stale fixture did not create a Rune tree artifact');
  }
}

run().catch((error) => {
  process.stderr.write(`Duplicate stale fixture failed: ${error.message}\n`);
  process.exitCode = 1;
});
