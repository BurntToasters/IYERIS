// Failure modes identified before the fixture mutation runner:
// 1. A missing or repeated Rune marker mutates too early/late or more than once.
// 2. A relative path escapes the allocated fixture root, or a symlinked root/parent/target redirects the write.
// 3. The runner overwrites in place and keeps the same file identity, leaving the stale-consent case untested.
// 4. The replacement bytes are not exact, or the original file is lost if replacement fails.
// 5. The fixture flag or injected permission path is absent, allowing a host Trash/elevation path.
// 6. The app exits before mutation, ignores the next scripted input, or hangs without an artifact.

import { spawn } from 'node:child_process';
import { Buffer } from 'node:buffer';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { clearTimeout, setTimeout } from 'node:timers';
import { fileURLToPath } from 'node:url';

const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDirectory, '../../..');
const [appArgument, fixtureRootArgument, treeArgument, scriptArgument, configurationArgument] =
  process.argv.slice(2);
const fixtureFlags = process.argv.slice(7);
const runTimeoutMs = 60_000;
const maxOutputBytes = 8 * 1024 * 1024;

function validatedReplacementTarget(fixtureRoot, mutation, permissionPath) {
  const root = path.resolve(fixtureRoot);
  const rootStats = fs.lstatSync(root);
  if (!rootStats.isDirectory() || rootStats.isSymbolicLink()) {
    throw new Error('Delete consent fixture root must be a real directory');
  }
  const realRoot = fs.realpathSync(root);
  const isolatedHome = path.join(root, 'isolated-home');
  const documents = path.join(isolatedHome, 'Documents');
  for (const directory of [isolatedHome, documents]) {
    const stats = fs.lstatSync(directory);
    if (!stats.isDirectory() || stats.isSymbolicLink()) {
      throw new Error(`Delete consent fixture path must be a real directory: ${directory}`);
    }
  }
  const realDocuments = fs.realpathSync(documents);
  const relativeDocuments = path.relative(realRoot, realDocuments);
  if (
    !relativeDocuments ||
    relativeDocuments === '..' ||
    relativeDocuments.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relativeDocuments)
  ) {
    throw new Error('Delete consent fixture Documents path must stay below its root');
  }

  if (
    !mutation ||
    typeof mutation.path !== 'string' ||
    typeof mutation.contents !== 'string' ||
    typeof mutation.marker !== 'string' ||
    !mutation.marker.startsWith('delete-')
  ) {
    throw new Error('Delete consent fixture mutation is invalid');
  }
  const relativePath = mutation.path.split('/').join(path.sep);
  const target = path.resolve(root, relativePath);
  const relativeTarget = path.relative(root, target);
  if (
    relativePath.split(path.sep).length !== 3 ||
    relativeTarget === '..' ||
    relativeTarget.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relativeTarget) ||
    path.dirname(target) !== documents ||
    target !== path.resolve(root, permissionPath)
  ) {
    throw new Error(
      'Delete consent fixture mutation must target the injected Documents permission path'
    );
  }

  const targetStats = fs.lstatSync(target);
  if (!targetStats.isFile() || targetStats.isSymbolicLink()) {
    throw new Error('Delete consent mutation target must be an existing regular fixture file');
  }
  return { target, documents, targetStats };
}

function replaceFixtureBytes(target, documents, targetStats, contents) {
  const originalBytes = fs.readFileSync(target);
  const replacementBytes = Buffer.from(contents);
  if (originalBytes.equals(replacementBytes)) {
    throw new Error('Replacement bytes must differ from the pre-consent file bytes');
  }
  const suffix = `${process.pid}-${Date.now()}`;
  const temporaryPath = path.join(documents, `.iyeris-delete-replacement-${suffix}.tmp`);
  const backupPath = path.join(documents, `.iyeris-delete-original-${suffix}.bak`);
  if (fs.existsSync(temporaryPath) || fs.existsSync(backupPath)) {
    throw new Error('Delete consent replacement temporary path already exists');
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
    throw new Error('Delete consent replacement is not a regular file');
  }
  if (targetStats.ino > 0 && replacementStats.ino === targetStats.ino) {
    throw new Error('Delete consent replacement retained the original file identity');
  }
  if (!fs.readFileSync(target).equals(replacementBytes)) {
    throw new Error('Delete consent replacement bytes differ from the fixture request');
  }
}

async function run() {
  if (
    !appArgument ||
    !fixtureRootArgument ||
    !treeArgument ||
    !scriptArgument ||
    !configurationArgument
  ) {
    throw new Error('Expected app, fixture root, tree output, script and mutation configuration');
  }
  const appPath = path.resolve(appArgument);
  const fixtureRoot = path.resolve(fixtureRootArgument);
  const treePath = path.resolve(treeArgument);
  const scriptPath = path.resolve(scriptArgument);
  let configuration;
  try {
    configuration = JSON.parse(configurationArgument);
  } catch (error) {
    throw new Error(`Delete consent configuration is invalid JSON: ${error.message}`, {
      cause: error,
    });
  }
  if (!fixtureFlags.includes('--iyeris-fixture-delete')) {
    throw new Error('Delete consent fixture runner requires the private delete backend flag');
  }
  const expectedPermissionFlag = `--iyeris-fixture-delete-permission=${path.resolve(
    fixtureRoot,
    configuration.permissionPath
  )}`;
  if (!fixtureFlags.includes(expectedPermissionFlag)) {
    throw new Error('Delete consent fixture runner requires its matching injected permission flag');
  }
  const replacement = validatedReplacementTarget(
    fixtureRoot,
    configuration.mutation,
    configuration.permissionPath
  );
  const expectedMarker = `rune-mark ${configuration.mutation.marker} `;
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
  let mutationCount = 0;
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
      outputError = new Error('Delete consent fixture output exceeded its size limit');
      child.kill('SIGTERM');
      return;
    }
    let markerOccurrences = 0;
    let markerIndex = 0;
    while ((markerIndex = stdout.indexOf(expectedMarker, markerIndex)) !== -1) {
      markerOccurrences += 1;
      markerIndex += expectedMarker.length;
    }
    if (markerOccurrences > 1) {
      mutationCount = markerOccurrences;
      mutationError = new Error(
        `Rune emitted mutation marker more than once: ${configuration.mutation.marker}`
      );
      child.kill('SIGTERM');
      return;
    }
    if (markerOccurrences === 1 && mutationCount === 0) {
      mutationCount = 1;
      try {
        replaceFixtureBytes(
          replacement.target,
          replacement.documents,
          replacement.targetStats,
          configuration.mutation.contents
        );
      } catch (error) {
        mutationError = error;
        child.kill('SIGTERM');
        return;
      }
    }
  });
  child.stderr.on('data', (chunk) => {
    stderr += chunk;
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      outputError = new Error('Delete consent fixture output exceeded its size limit');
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
  if (timedOut) throw new Error('Delete consent fixture timed out before the app finished');
  if (mutationCount !== 1) {
    throw new Error(`App exited without the ${configuration.mutation.marker} mutation marker`);
  }
  if (result.code !== 0) {
    throw new Error(
      `App exited with ${result.code ?? result.signal} during delete consent fixture`
    );
  }
}

run().catch((error) => {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
});
