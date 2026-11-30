// Fixture mutation failure modes identified before implementing this runner:
// 1. The selected target escapes the private fixture root or is reached through a symlink.
// 2. The app never finishes reading the original bytes, so the mutation does not race the result.
// 3. The fixture mutation changes the path or file identity instead of only replacing its bytes.
// 4. Another home fixture file changes, making the evidence unable to isolate checksum behavior.
// 5. The app publishes the original digest, misses the invalidation, or never hashes the replacement.
// 6. The audit/read markers are missing, malformed, duplicated, or unrelated to this target.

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
const [appArgument, fixtureRootArgument, treeArgument, scriptArgument, evidenceArgument, mutationArgument] =
  process.argv.slice(2);
const runTimeoutMs = 120_000;
const maxOutputBytes = 8 * 1024 * 1024;
const readMarkerPrefix = '[IYERIS_CHECKSUM_READ] ';

function sha256(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

function snapshotTree(root, relative = '') {
  const directory = path.resolve(root, relative);
  const entries = [];
  for (const name of fs.readdirSync(directory).sort()) {
    const childRelative = relative ? `${relative}/${name}` : name;
    const childPath = path.join(directory, name);
    const stats = fs.lstatSync(childPath);
    if (stats.isSymbolicLink()) throw new Error(`Private fixture contains a symlink: ${childRelative}`);
    if (stats.isDirectory()) {
      entries.push({ path: childRelative, type: 'directory', mode: stats.mode & 0o777 });
      entries.push(...snapshotTree(root, childRelative));
    } else if (stats.isFile()) {
      const bytes = fs.readFileSync(childPath);
      entries.push({
        path: childRelative,
        type: 'file',
        mode: stats.mode & 0o777,
        size: stats.size,
        sha256: sha256(bytes),
        modifiedMs: stats.mtimeMs,
      });
    } else {
      throw new Error(`Private fixture contains a non-file entry: ${childRelative}`);
    }
  }
  return entries;
}

function validate(fixtureRootArgument, treeArgument, evidenceArgument, mutation) {
  const fixtureRoot = path.resolve(fixtureRootArgument);
  const rootStats = fs.lstatSync(fixtureRoot);
  if (!rootStats.isDirectory() || rootStats.isSymbolicLink()) {
    throw new Error('Checksum invalidation fixture root must be a real directory');
  }
  const realRoot = fs.realpathSync(fixtureRoot);
  const home = path.join(fixtureRoot, 'isolated-home');
  let current = fixtureRoot;
  for (const segment of ['isolated-home', 'Documents']) {
    current = path.join(current, segment);
    const stats = fs.lstatSync(current);
    if (!stats.isDirectory() || stats.isSymbolicLink()) {
      throw new Error(`Checksum invalidation ancestor must be a real directory: ${segment}`);
    }
    const relative = path.relative(realRoot, fs.realpathSync(current));
    if (!relative || relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
      throw new Error(`Checksum invalidation ancestor escaped its fixture root: ${segment}`);
    }
  }

  if (
    !mutation ||
    mutation.path !== 'isolated-home/Documents/auto-under-limit.bin' ||
    typeof mutation.replacementByte !== 'string' ||
    Buffer.byteLength(mutation.replacementByte, 'utf8') !== 1 ||
    !Number.isSafeInteger(mutation.expectedBytes) ||
    typeof mutation.expectedOriginalSha256 !== 'string' ||
    typeof mutation.expectedReplacementSha256 !== 'string' ||
    !Number.isInteger(mutation.expectedReadRecords) ||
    mutation.expectedReadRecords < 2
  ) {
    throw new Error('Checksum invalidation mutation contract is invalid');
  }

  const target = path.resolve(fixtureRoot, ...mutation.path.split('/'));
  const relativeTarget = path.relative(realRoot, fs.realpathSync(target));
  if (
    relativeTarget !== path.relative(realRoot, target) ||
    relativeTarget === '..' ||
    relativeTarget.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relativeTarget) ||
    path.dirname(target) !== current ||
    path.dirname(path.resolve(evidenceArgument)) !== path.dirname(path.resolve(treeArgument))
  ) {
    throw new Error('Checksum target/evidence path must stay inside the private fixture and output roots');
  }
  const targetStats = fs.lstatSync(target);
  if (!targetStats.isFile() || targetStats.isSymbolicLink()) {
    throw new Error('Checksum invalidation target must be an existing regular file');
  }
  const originalBytes = fs.readFileSync(target);
  if (originalBytes.length !== mutation.expectedBytes || sha256(originalBytes) !== mutation.expectedOriginalSha256) {
    throw new Error('Checksum invalidation original file does not match the expected fixture bytes');
  }
  const replacementBytes = Buffer.alloc(originalBytes.length, Buffer.from(mutation.replacementByte)[0]);
  if (originalBytes.equals(replacementBytes) || sha256(replacementBytes) !== mutation.expectedReplacementSha256) {
    throw new Error('Checksum invalidation replacement bytes do not match their expected digest');
  }
  return {
    fixtureRoot,
    home,
    target,
    targetStats,
    originalSha256: sha256(originalBytes),
    replacementBytes,
    originalSnapshot: snapshotTree(home),
  };
}

function sameIdentity(before, after) {
  return before.dev === after.dev && before.ino === after.ino;
}

function mutateInPlace(validated) {
  const { target, targetStats, replacementBytes } = validated;
  const currentStats = fs.lstatSync(target);
  if (!currentStats.isFile() || currentStats.isSymbolicLink() || !sameIdentity(targetStats, currentStats)) {
    throw new Error('Checksum target identity changed before the same-path mutation');
  }
  fs.writeFileSync(target, replacementBytes);
  const afterStats = fs.lstatSync(target);
  const afterBytes = fs.readFileSync(target);
  if (
    !afterStats.isFile() ||
    afterStats.isSymbolicLink() ||
    afterBytes.length !== replacementBytes.length ||
    !afterBytes.equals(replacementBytes) ||
    !sameIdentity(targetStats, afterStats)
  ) {
    throw new Error('Checksum mutation did not replace bytes in place at the same file identity');
  }
  return { samePath: true, sameFileIdentity: true, bytes: afterBytes.length, replacementSha256: sha256(afterBytes) };
}

function compareSnapshots(before, after, targetRelative, expectedReplacementSha256) {
  const beforeByPath = new Map(before.map((entry) => [entry.path, entry]));
  const afterByPath = new Map(after.map((entry) => [entry.path, entry]));
  const paths = [...new Set([...beforeByPath.keys(), ...afterByPath.keys()])].sort();
  const changedPaths = [];
  for (const relative of paths) {
    const left = beforeByPath.get(relative);
    const right = afterByPath.get(relative);
    if (JSON.stringify(left) !== JSON.stringify(right)) changedPaths.push(relative);
  }
  const targetBefore = beforeByPath.get(targetRelative);
  const targetAfter = afterByPath.get(targetRelative);
  const targetProof = Boolean(
    targetBefore &&
      targetAfter &&
      targetBefore.type === 'file' &&
      targetAfter.type === 'file' &&
      targetBefore.size === targetAfter.size &&
      targetAfter.sha256 === expectedReplacementSha256
  );
  const otherChangedPaths = changedPaths.filter((relative) => relative !== targetRelative);
  return { changedPaths, otherChangedPaths, targetProof, onlyTargetChanged: targetProof && otherChangedPaths.length === 0 };
}

function processReadMarker(line, expectedTarget, readRecords, onFirstRead) {
  if (!line.startsWith(readMarkerPrefix)) return;
  let record;
  try {
    record = JSON.parse(line.slice(readMarkerPrefix.length));
  } catch (error) {
    throw new Error(`Checksum read marker is invalid JSON: ${error.message}`);
  }
  const actualPath = typeof record.path === 'string' ? path.resolve(record.path) : null;
  if (
    typeof record.operation_id !== 'string' ||
    record.operation_id.length === 0 ||
    readRecords.some((previous) => previous.operationId === record.operation_id) ||
    record.source !== 'automatic' ||
    record.algorithm !== 'sha256' ||
    actualPath !== expectedTarget
  ) {
    throw new Error('Checksum read marker does not identify a distinct automatic SHA-256 operation on the fixture target');
  }
  readRecords.push({
    operationId: record.operation_id,
    source: record.source,
    algorithm: record.algorithm,
    path: record.path,
  });
  if (readRecords.length === 1) onFirstRead();
}

async function main() {
  if (!appArgument || !fixtureRootArgument || !treeArgument || !scriptArgument || !evidenceArgument || !mutationArgument) {
    throw new Error('Expected app, fixture root, tree, script, evidence, and mutation arguments');
  }
  let mutation;
  try {
    mutation = JSON.parse(mutationArgument);
  } catch (error) {
    throw new Error(`Checksum invalidation mutation is invalid JSON: ${error.message}`, { cause: error });
  }
  const appPath = path.resolve(appArgument);
  const treePath = path.resolve(treeArgument);
  const scriptPath = path.resolve(scriptArgument);
  const evidencePath = path.resolve(evidenceArgument);
  const validated = validate(fixtureRootArgument, treePath, evidencePath, mutation);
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
      '--iyeris-fixture-root',
      validated.fixtureRoot,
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
  let stderrRemainder = '';
  const readRecords = [];
  let mutationProof = null;
  let mutationError = null;
  let outputError = null;
  let timedOut = false;
  const onFirstRead = () => {
    if (mutationProof !== null) throw new Error('Checksum same-path mutation was requested more than once');
    if (child.exitCode !== null) throw new Error('App exited before same-path checksum mutation');
    mutationProof = mutateInPlace(validated);
  };
  const timeout = setTimeout(() => {
    timedOut = true;
    child.kill('SIGTERM');
  }, runTimeoutMs);
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  child.stdout.on('data', (chunk) => {
    stdout += chunk;
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      outputError = new Error('Checksum invalidation fixture output exceeded its size limit');
      child.kill('SIGTERM');
    }
  });
  child.stderr.on('data', (chunk) => {
    stderr += chunk;
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      outputError = new Error('Checksum invalidation fixture output exceeded its size limit');
      child.kill('SIGTERM');
      return;
    }
    stderrRemainder += chunk;
    const lines = stderrRemainder.split(/\r?\n/);
    stderrRemainder = lines.pop() ?? '';
    for (const line of lines) {
      try {
        processReadMarker(line, validated.target, readRecords, onFirstRead);
      } catch (error) {
        mutationError = error;
        child.kill('SIGTERM');
        break;
      }
    }
  });

  const exit = await new Promise((resolve) => {
    child.once('error', (error) => resolve({ error }));
    child.once('close', (code, signal) => resolve({ code, signal }));
  });
  clearTimeout(timeout);
  if (stderrRemainder) {
    try {
      processReadMarker(stderrRemainder, validated.target, readRecords, onFirstRead);
    } catch (error) {
      mutationError ??= error;
    }
  }

  let snapshotProof = null;
  try {
    snapshotProof = compareSnapshots(
      validated.originalSnapshot,
      snapshotTree(validated.home),
      mutation.path.replaceAll('\\', '/').replace(/^isolated-home\//, ''),
      mutation.expectedReplacementSha256
    );
  } catch (error) {
    mutationError ??= error;
  }
  const ok = Boolean(
    exit.code === 0 &&
      mutationProof &&
      mutationError === null &&
      outputError === null &&
      !timedOut &&
      readRecords.length === mutation.expectedReadRecords &&
      snapshotProof?.onlyTargetChanged
  );
  const evidence = {
    schema: 1,
    ok,
    scenario: 'browser-checksum-auto-same-path-invalidation',
    mutation: {
      path: mutation.path,
      afterReadRecord: 1,
      source: 'automatic',
      algorithm: 'sha256',
      bytes: mutationProof?.bytes ?? null,
      originalSha256: validated.originalSha256,
      replacementSha256: mutationProof?.replacementSha256 ?? null,
      samePath: mutationProof?.samePath ?? false,
      sameFileIdentity: mutationProof?.sameFileIdentity ?? false,
    },
    checksumReadRecords: readRecords,
    changedHomePaths: snapshotProof?.changedPaths ?? [],
    otherChangedHomePaths: snapshotProof?.otherChangedPaths ?? [],
    onlyTargetChanged: snapshotProof?.onlyTargetChanged ?? false,
    appExit: exit.code ?? null,
    appSignal: exit.signal ?? null,
    timedOut,
    ...(mutationError ? { error: mutationError.message } : {}),
    ...(outputError ? { outputError: outputError.message } : {}),
    ...(exit.error ? { spawnError: exit.error.message } : {}),
  };
  fs.writeFileSync(evidencePath, `${JSON.stringify(evidence, null, 2)}\n`);
  if (stdout) process.stdout.write(stdout);
  if (stderr) process.stderr.write(stderr);
  if (!ok) {
    const details = mutationError?.message ?? outputError?.message ?? (timedOut ? 'timed out' : 'contract not met');
    process.stderr.write(`Checksum invalidation fixture evidence failed: ${details}\n`);
    process.exitCode = 1;
  }
}

main().catch((error) => {
  process.stderr.write(`Checksum invalidation fixture failed: ${error.stack ?? error.message}\n`);
  process.exitCode = 1;
});
