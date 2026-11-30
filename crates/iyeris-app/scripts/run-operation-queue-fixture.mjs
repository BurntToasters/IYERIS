// Failure modes are listed in operation-queue-failure-modes.md before this runner was added.

import { spawn } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { clearTimeout, setTimeout } from 'node:timers';
import { fileURLToPath } from 'node:url';

const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDirectory, '../../..');
const [appArgument, fixtureRootArgument, treeArgument, scriptArgument, evidenceArgument, configArgument] =
  process.argv.slice(2, 8);
const fixtureFlags = process.argv.slice(8);
const maxOutputBytes = 8 * 1024 * 1024;

function sha256(filePath) {
  return createHash('sha256').update(fs.readFileSync(filePath)).digest('hex');
}

function validateFixturePath(fixtureRoot, relativePath) {
  if (typeof relativePath !== 'string' || relativePath.length === 0 || path.isAbsolute(relativePath)) {
    throw new Error('Operation queue fixture path must be a non-empty relative path');
  }
  const root = path.resolve(fixtureRoot);
  const rootStat = fs.lstatSync(root);
  if (!rootStat.isDirectory() || rootStat.isSymbolicLink()) {
    throw new Error('Operation queue fixture root must be a real directory');
  }
  const realRoot = fs.realpathSync(root);
  const target = path.resolve(root, relativePath.split('/').join(path.sep));
  const relativeTarget = path.relative(realRoot, target);
  if (
    !relativeTarget ||
    relativeTarget === '..' ||
    relativeTarget.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relativeTarget)
  ) {
    throw new Error('Operation queue fixture path escapes the private root');
  }
  const parent = path.dirname(target);
  const parentStat = fs.lstatSync(parent);
  if (!parentStat.isDirectory() || parentStat.isSymbolicLink()) {
    throw new Error('Operation queue fixture source parent must be a real directory');
  }
  const sourceStat = fs.lstatSync(target);
  if (!sourceStat.isFile() || sourceStat.isSymbolicLink()) {
    throw new Error('Operation queue fixture source must be a regular file');
  }
  return { root: realRoot, target, parent, sourceStat };
}

function validateConfig(value) {
  if (!value || typeof value !== 'object' || Array.isArray(value)) {
    throw new Error('Operation queue fixture configuration must be an object');
  }
  const mutation = value.sourceMutation;
  if (!mutation || typeof mutation !== 'object' || Array.isArray(mutation)) {
    throw new Error('Operation queue fixture source mutation is missing');
  }
  if (
    typeof mutation.hideAtMarker !== 'string' ||
    !/^queue-[a-z0-9-]+$/.test(mutation.hideAtMarker) ||
    (mutation.restoreAtMarker !== undefined &&
      (typeof mutation.restoreAtMarker !== 'string' ||
        !/^queue-[a-z0-9-]+$/.test(mutation.restoreAtMarker)))
  ) {
    throw new Error('Operation queue fixture marker name is invalid');
  }
  const timeoutMs = Number(value.timeoutMs ?? 60_000);
  if (!Number.isSafeInteger(timeoutMs) || timeoutMs < 1_000 || timeoutMs > 120_000) {
    throw new Error('Operation queue fixture timeout must be in 1000..120000 ms');
  }
  return { mutation, timeoutMs };
}

async function run() {
  if (!appArgument || !fixtureRootArgument || !treeArgument || !scriptArgument || !evidenceArgument || !configArgument) {
    throw new Error('Expected app, fixture root, tree, script, evidence, and queue mutation configuration');
  }

  const appPath = path.resolve(appArgument);
  const fixtureRoot = path.resolve(fixtureRootArgument);
  const treePath = path.resolve(treeArgument);
  const scriptPath = path.resolve(scriptArgument);
  const evidencePath = path.resolve(evidenceArgument);
  const configuration = validateConfig(JSON.parse(configArgument));
  const { mutation, timeoutMs } = configuration;
  const source = validateFixturePath(fixtureRoot, mutation.source);
  const hiddenPath = path.join(source.parent, `.iyeris-operation-queue-hidden-${process.pid}`);
  const sourceRelative = path.relative(source.root, source.target).split(path.sep).join('/');
  if (fs.existsSync(hiddenPath)) throw new Error('Operation queue fixture hold path already exists');

  const events = {
    hide: { name: mutation.hideAtMarker, count: 0, changed: false },
    restore: mutation.restoreAtMarker
      ? { name: mutation.restoreAtMarker, count: 0, changed: false }
      : null,
  };
  const evidence = {
    schema: 1,
    scenario: path.basename(scriptPath, path.extname(scriptPath)),
    source: sourceRelative,
    fixtureRoot: '<fixture-root>',
    sourceSha256Before: sha256(source.target),
    sourceIdentityBefore: source.sourceStat.ino || null,
    hiddenPath: path.relative(source.root, hiddenPath).split(path.sep).join('/'),
    hiddenSha256: null,
    hiddenIdentity: null,
    markers: [],
    restoredAtMarker: null,
    restoredByCleanup: false,
    sourceSha256After: null,
    sourceIdentityAfter: null,
    ok: false,
  };

  let stdout = '';
  let stderr = '';
  let lineBuffer = '';
  let mutationError = null;
  let outputError = null;
  let timedOut = false;
  let hidden = false;

  const hideSource = () => {
    if (hidden || !fs.existsSync(source.target) || fs.existsSync(hiddenPath)) {
      throw new Error('Operation queue source could not be hidden exactly once');
    }
    const before = fs.lstatSync(source.target);
    if (!before.isFile() || before.isSymbolicLink()) {
      throw new Error('Operation queue source identity changed before failure injection');
    }
    fs.renameSync(source.target, hiddenPath);
    hidden = true;
    const held = fs.lstatSync(hiddenPath);
    if (!held.isFile() || held.isSymbolicLink() || (before.ino > 0 && held.ino !== before.ino)) {
      throw new Error('Operation queue fixture did not preserve the hidden source identity');
    }
    evidence.hiddenSha256 = sha256(hiddenPath);
    evidence.hiddenIdentity = held.ino || null;
    if (evidence.hiddenSha256 !== evidence.sourceSha256Before) {
      throw new Error('Hidden source bytes changed during failure injection');
    }
    events.hide.changed = true;
  };

  const restoreSource = (markerName) => {
    if (!hidden || !fs.existsSync(hiddenPath) || fs.existsSync(source.target)) {
      throw new Error('Operation queue source could not be restored to its captured path');
    }
    const held = fs.lstatSync(hiddenPath);
    if (
      !held.isFile() ||
      held.isSymbolicLink() ||
      sha256(hiddenPath) !== evidence.sourceSha256Before ||
      (evidence.sourceIdentityBefore && held.ino !== evidence.sourceIdentityBefore)
    ) {
      throw new Error('Operation queue source changed while hidden');
    }
    fs.renameSync(hiddenPath, source.target);
    hidden = false;
    const restored = fs.lstatSync(source.target);
    if (
      !restored.isFile() ||
      restored.isSymbolicLink() ||
      sha256(source.target) !== evidence.sourceSha256Before ||
      (evidence.sourceIdentityBefore && restored.ino !== evidence.sourceIdentityBefore)
    ) {
      throw new Error('Operation queue fixture source bytes or identity were not restored');
    }
    evidence.restoredAtMarker = markerName;
    events.restore && (events.restore.changed = true);
  };

  const processLine = (line) => {
    const marker = line.match(/^rune-mark (queue-[a-z0-9-]+)(?:\s|$)/)?.[1];
    if (!marker) return;
    evidence.markers.push(marker);
    for (const event of [events.hide, events.restore].filter(Boolean)) {
      if (event.name !== marker) continue;
      event.count += 1;
      if (event.count > 1) throw new Error(`Rune repeated operation queue marker ${marker}`);
      if (event === events.hide) hideSource();
      else restoreSource(marker);
    }
  };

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

  const timeout = setTimeout(() => {
    timedOut = true;
    child.kill('SIGTERM');
  }, timeoutMs);
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  child.stdout.on('data', (chunk) => {
    stdout += chunk;
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      outputError = new Error('Operation queue fixture output exceeded its size limit');
      child.kill('SIGTERM');
      return;
    }
    lineBuffer += chunk;
    const lines = lineBuffer.split(/\r?\n/);
    lineBuffer = lines.pop() ?? '';
    for (const line of lines) {
      try {
        processLine(line);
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
      outputError = new Error('Operation queue fixture output exceeded its size limit');
      child.kill('SIGTERM');
    }
  });

  let result;
  try {
    result = await new Promise((resolve, reject) => {
      child.once('error', reject);
      child.once('close', (code, signal) => resolve({ code, signal }));
    });
  } finally {
    clearTimeout(timeout);
    try {
      if (lineBuffer) processLine(lineBuffer);
    } finally {
      if (hidden && fs.existsSync(hiddenPath) && !fs.existsSync(source.target)) {
        restoreSource(null);
        evidence.restoredByCleanup = true;
      }
    }
  }

  evidence.sourceSha256After = fs.existsSync(source.target) ? sha256(source.target) : null;
  evidence.sourceIdentityAfter = fs.existsSync(source.target) ? fs.lstatSync(source.target).ino || null : null;
  evidence.ok =
    events.hide.count === 1 &&
    events.hide.changed &&
    (!events.restore || (events.restore.count === 1 && events.restore.changed)) &&
    evidence.sourceSha256After === evidence.sourceSha256Before &&
    (!evidence.sourceIdentityBefore || evidence.sourceIdentityAfter === evidence.sourceIdentityBefore) &&
    !fs.existsSync(hiddenPath);
  fs.writeFileSync(evidencePath, `${JSON.stringify(evidence, null, 2)}\n`);

  process.stdout.write(stdout);
  process.stderr.write(stderr);
  if (outputError) throw outputError;
  if (mutationError) throw mutationError;
  if (timedOut) throw new Error('Operation queue fixture timed out before the app finished');
  if (events.hide.count !== 1) {
    throw new Error(`App exited without the ${mutation.hideAtMarker} mutation marker`);
  }
  if (events.restore && events.restore.count !== 1) {
    throw new Error(`App exited without the ${mutation.restoreAtMarker} restoration marker`);
  }
  if (result?.code !== 0) {
    throw new Error(`App exited with ${result?.code ?? result?.signal} during operation queue fixture`);
  }
  if (!evidence.ok) throw new Error('Operation queue source mutation evidence did not verify');
}

run().catch((error) => {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
});
