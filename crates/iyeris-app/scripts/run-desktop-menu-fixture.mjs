// 1. A context action escapes the fixture by invoking a host app, terminal, file manager, or share surface.
// 2. A result receipt records the selected row rather than the exact clicked item or captured pane.
// 3. Open With launches the wrong app id, accepts a stale enumeration, or writes a receipt after failure.
// 4. The native action appears successful without its target/platform failure in accessible status.
// 5. An action mutates the isolated files even though the fixture contract is receipt-only.
// 6. A missing/malformed receipt or renderer tree is treated as success, or a failed run loses its artifact.

import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { spawnSync } from 'node:child_process';

const [appArgument, fixtureRootArgument, treeArgument, scriptArgument, evidenceArgument, configArgument] =
  process.argv.slice(2);
const timeoutMs = 60_000;
const maxOutputBytes = 8 * 1024 * 1024;

function requireRealDirectory(directory, label) {
  const stats = fs.lstatSync(directory);
  if (!stats.isDirectory() || stats.isSymbolicLink()) {
    throw new Error(`${label} must be a real directory`);
  }
}

function fixtureTreeSnapshot(root, relativeDirectory) {
  const absoluteRoot = path.resolve(root);
  const absoluteDirectory = path.resolve(absoluteRoot, relativeDirectory);
  const relative = path.relative(absoluteRoot, absoluteDirectory);
  if (
    !relative ||
    relative === '..' ||
    relative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relative)
  ) {
    throw new Error('Snapshot directory must be below the fixture root');
  }
  const realRoot = fs.realpathSync(absoluteRoot);
  const realDirectory = fs.realpathSync(absoluteDirectory);
  const realRelative = path.relative(realRoot, realDirectory);
  if (
    !realRelative ||
    realRelative === '..' ||
    realRelative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(realRelative)
  ) {
    throw new Error('Snapshot directory resolves outside the fixture root');
  }

  const entries = [];
  const visit = (absolutePath, relativePath) => {
    const stats = fs.lstatSync(absolutePath);
    const identity = {
      path: relativePath,
      mode: stats.mode & 0o777,
      ...(stats.ino > 0 ? { ino: stats.ino } : {}),
      ...(stats.dev > 0 ? { dev: stats.dev } : {}),
      mtimeMs: stats.mtimeMs,
    };
    if (stats.isSymbolicLink()) {
      entries.push({ ...identity, type: 'symlink', target: fs.readlinkSync(absolutePath) });
      return;
    }
    if (stats.isDirectory()) {
      entries.push({ ...identity, type: 'directory' });
      for (const name of fs.readdirSync(absolutePath).sort()) {
        visit(path.join(absolutePath, name), path.posix.join(relativePath, name));
      }
      return;
    }
    if (stats.isFile()) {
      const bytes = fs.readFileSync(absolutePath);
      entries.push({
        ...identity,
        type: 'file',
        bytes: bytes.length,
        sha256: createHash('sha256').update(bytes).digest('hex'),
      });
      return;
    }
    entries.push({ ...identity, type: 'other' });
  };
  visit(absoluteDirectory, relative);
  return entries;
}

function findKey(node, key) {
  if (!node || typeof node !== 'object') return null;
  if (node.key === key) return node;
  for (const child of node.children ?? []) {
    const found = findKey(child, key);
    if (found) return found;
  }
  return null;
}

function normalizedTarget(value, fixtureRoot) {
  if (typeof value !== 'string') return value;
  const absolute = path.resolve(value);
  const relative = path.relative(path.resolve(fixtureRoot), absolute);
  if (
    !relative ||
    relative === '..' ||
    relative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relative)
  ) {
    throw new Error(`Open With receipt target is outside the fixture root: ${value}`);
  }
  return relative.split(path.sep).join('/');
}

function normalizeOpenWithReceipts(receipts, fixtureRoot) {
  const enumerations = Array.isArray(receipts?.enumerations) ? receipts.enumerations : [];
  const launches = Array.isArray(receipts?.launches) ? receipts.launches : [];
  return {
    enumerations: enumerations.map((receipt) => ({
      target: normalizedTarget(receipt.target, fixtureRoot),
      status: receipt.status,
      ...(Array.isArray(receipt.appIds)
        ? { appIds: receipt.appIds }
        : Array.isArray(receipt.apps) && receipt.apps.length > 0
          ? { appIds: receipt.apps.map((app) => app.id) }
          : {}),
    })),
    launches: launches.map((receipt) => ({
      target: normalizedTarget(receipt.target, fixtureRoot),
      appId: receipt.appId,
      result: receipt.result,
    })),
  };
}

function run() {
  if (!appArgument || !fixtureRootArgument || !treeArgument || !scriptArgument || !evidenceArgument) {
    throw new Error('Expected app, fixture root, tree, script, and evidence paths');
  }
  let config;
  try {
    config = JSON.parse(configArgument ?? '{}');
  } catch (error) {
    throw new Error(`Desktop-menu fixture configuration is invalid JSON: ${error.message}`, {
      cause: error,
    });
  }

  const appPath = path.resolve(appArgument);
  const fixtureRoot = path.resolve(fixtureRootArgument);
  const treePath = path.resolve(treeArgument);
  const scriptPath = path.resolve(scriptArgument);
  const evidencePath = path.resolve(evidenceArgument);
  requireRealDirectory(fixtureRoot, 'Desktop-menu fixture root');
  requireRealDirectory(path.join(fixtureRoot, 'isolated-home'), 'Desktop-menu isolated home');
  requireRealDirectory(path.join(fixtureRoot, 'profile'), 'Desktop-menu fixture profile');
  if (!fs.statSync(appPath).isFile()) throw new Error('Desktop-menu app binary is missing');
  if (!fs.statSync(scriptPath).isFile()) throw new Error('Desktop-menu event script is missing');

  const before = fixtureTreeSnapshot(fixtureRoot, 'isolated-home');
  const fixtureFlags = Array.isArray(config.fixtureFlags) ? config.fixtureFlags : [];
  if (fixtureFlags.some((flag) => typeof flag !== 'string' || !flag.startsWith('--iyeris-fixture-'))) {
    throw new Error('Desktop-menu fixture flags must use the isolated fixture namespace');
  }
  const size = typeof config.captureAtSize === 'string' ? config.captureAtSize : null;
  const args = [
    '--scene',
    'browser-fixture',
    '--script',
    scriptPath,
    '--realtime',
    '--at',
    'mark:done+0.1',
    '--tree',
    treePath,
    ...(size ? ['--size', size, '--snap', path.resolve(config.pngPath)] : []),
    ...fixtureFlags,
    '--iyeris-fixture-root',
    fixtureRoot,
  ];
  const child = spawnSync(appPath, args, {
    cwd: path.resolve(path.dirname(scriptPath), '../../..'),
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout: config.timeoutMs ?? timeoutMs,
    maxBuffer: maxOutputBytes,
    env: process.env,
  });

  if (child.stdout) process.stdout.write(child.stdout);
  if (child.stderr) process.stderr.write(child.stderr);
  const problems = [];
  if (child.error) problems.push(`App run failed: ${child.error.message}`);
  if (child.status !== 0) problems.push(`App exited with ${child.status ?? child.signal}`);

  let tree = null;
  try {
    tree = JSON.parse(fs.readFileSync(treePath, 'utf8'));
  } catch (error) {
    problems.push(`Renderer tree is missing or invalid: ${error.message}`);
  }
  const actionStatus = tree?.accessibility
    ? findKey(tree.accessibility, 'action-status')?.name ?? ''
    : '';
  if (config.statusIncludes && !actionStatus.includes(config.statusIncludes)) {
    problems.push(`Action status omitted expected feedback: ${config.statusIncludes}`);
  }
  if (config.requireNoSystemAction && !actionStatus.includes('no system action was performed')) {
    problems.push('Fixture action did not report that no system action was performed');
  }

  const receiptPath = path.join(fixtureRoot, 'profile', 'desktop-menu-receipts.json');
  let actualOpenWith = { enumerations: [], launches: [] };
  if (fs.existsSync(receiptPath)) {
    try {
      actualOpenWith = normalizeOpenWithReceipts(
        JSON.parse(fs.readFileSync(receiptPath, 'utf8')),
        fixtureRoot
      );
    } catch (error) {
      problems.push(`Open With receipt is invalid: ${error.message}`);
    }
  }
  const expectedOpenWith = config.expectedOpenWith;
  if (expectedOpenWith === null) {
    if (actualOpenWith.launches.length > 0) {
      problems.push(`Unexpected Open With launches: ${JSON.stringify(actualOpenWith.launches)}`);
    }
  } else {
    const expected = expectedOpenWith ?? { enumerations: [], launches: [] };
    if (JSON.stringify(actualOpenWith) !== JSON.stringify(expected)) {
      problems.push(
        `Open With receipts differ: got ${JSON.stringify(actualOpenWith)}, expected ${JSON.stringify(expected)}`
      );
    }
  }

  let after = null;
  let isolatedHomeUnchanged = false;
  try {
    after = fixtureTreeSnapshot(fixtureRoot, 'isolated-home');
    isolatedHomeUnchanged = JSON.stringify(before) === JSON.stringify(after);
    if (!isolatedHomeUnchanged) problems.push('Receipt-only action changed the isolated fixture files');
  } catch (error) {
    problems.push(`Could not recheck the isolated fixture: ${error.message}`);
  }

  const evidence = {
    schema: 1,
    caseName: config.caseName ?? 'unknown',
    appExitCode: child.status,
    actionStatus,
    expectedOpenWith: expectedOpenWith ?? null,
    actualOpenWith,
    isolatedHomeUnchanged,
    failureCount: problems.length,
    failures: problems,
  };
  fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
  fs.writeFileSync(evidencePath, `${JSON.stringify(evidence, null, 2)}\n`);
  if (problems.length > 0) {
    for (const problem of problems) process.stderr.write(`${problem}\n`);
    process.exitCode = 1;
  }
}

try {
  run();
} catch (error) {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
}
