// Failure modes are recorded in permission-edit-failure-modes.md before this runner.
import { createHash } from 'node:crypto';
import { spawn, spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { clearTimeout, setTimeout } from 'node:timers';
import { fileURLToPath } from 'node:url';
import permissionEditCases from './browser-permission-edit-cases.mjs';
import { decodeRgbaPng } from './preview-fixture-images.mjs';

const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDirectory, '../../..');
const prepareScript = path.join(scriptDirectory, 'prepare-shell-fixture.mjs');
const [appArgument, outputRootArgument, filterArgument = '', phaseArgument = 'integrated'] =
  process.argv.slice(2);
const runTimeoutMs = 60_000;
const maxOutputBytes = 8 * 1024 * 1024;
const readmeBytes = Buffer.from('visible fixture file\n');
const downloadBytes = Buffer.from('download fixture file\n');
const nestedBytes = Buffer.from('nested fixture file\n');
const replacementReadyPrefix = 'rune-mark permission-replacement-ready ';
const donePrefix = 'rune-mark done ';

function sha256(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

function requireRealDirectory(directory, label) {
  const stats = fs.lstatSync(directory);
  if (!stats.isDirectory() || stats.isSymbolicLink()) {
    throw new Error(`${label} must be a real directory`);
  }
  return fs.realpathSync(directory);
}

function safePath(root, relative, label) {
  if (typeof relative !== 'string' || !relative || path.isAbsolute(relative)) {
    throw new Error(`${label} must be a non-empty relative fixture path`);
  }
  const normalized = relative.split(/[\\/]+/u).join(path.sep);
  const target = path.resolve(root, normalized);
  const within = path.relative(path.resolve(root), target);
  if (
    !within ||
    within === '..' ||
    within.startsWith(`..${path.sep}`) ||
    path.isAbsolute(within)
  ) {
    throw new Error(`${label} escapes the fixture root`);
  }
  return target;
}

function requireFixtureAncestors(root, target, allowFinalSymlink = false) {
  const realRoot = requireRealDirectory(root, 'Permission fixture root');
  const relative = path.relative(realRoot, path.resolve(target));
  if (
    !relative ||
    relative === '..' ||
    relative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relative)
  ) {
    throw new Error(`Permission fixture path escapes its root: ${target}`);
  }
  const parts = relative.split(path.sep);
  let current = realRoot;
  for (let index = 0; index < parts.length; index += 1) {
    current = path.join(current, parts[index]);
    const stats = fs.lstatSync(current);
    if (stats.isSymbolicLink()) {
      if (allowFinalSymlink && index === parts.length - 1) return;
      throw new Error(`Permission fixture ancestor is a symlink: ${current}`);
    }
    if (index < parts.length - 1 && !stats.isDirectory()) {
      throw new Error(`Permission fixture ancestor is not a directory: ${current}`);
    }
  }
}

function readOpenFile(handle) {
  const stats = fs.fstatSync(handle);
  const buffer = Buffer.alloc(stats.size);
  const bytesRead = fs.readSync(handle, buffer, 0, stats.size, 0);
  return bytesRead === buffer.length ? buffer : buffer.subarray(0, bytesRead);
}

function snapshotTree(root, relative = '.', readableHandles = new Map()) {
  const absoluteRoot = path.resolve(root);
  const start = relative === '.' ? absoluteRoot : safePath(absoluteRoot, relative, 'Snapshot path');
  if (relative === '.') requireRealDirectory(start, 'Snapshot root');
  else requireFixtureAncestors(absoluteRoot, start);
  const entries = [];
  const visit = (absolutePath, relativePath) => {
    const stats = fs.lstatSync(absolutePath);
    const entry = {
      path: relativePath,
      type: stats.isDirectory()
        ? 'directory'
        : stats.isFile()
          ? 'file'
          : stats.isSymbolicLink()
            ? 'symlink'
            : 'other',
      ...(process.platform === 'win32' ? {} : { mode: stats.mode & 0o7777 }),
      ...(stats.dev > 0 ? { dev: stats.dev } : {}),
      ...(stats.ino > 0 ? { ino: stats.ino } : {}),
    };
    if (stats.isSymbolicLink()) {
      entries.push({ ...entry, target: fs.readlinkSync(absolutePath) });
      return;
    }
    if (stats.isDirectory()) {
      entries.push(entry);
      for (const name of fs.readdirSync(absolutePath).sort()) {
        visit(path.join(absolutePath, name), path.posix.join(relativePath, name));
      }
      return;
    }
    if (stats.isFile()) {
      const handle = readableHandles.get(absolutePath);
      const bytes = handle === undefined ? fs.readFileSync(absolutePath) : readOpenFile(handle);
      entries.push({ ...entry, bytes: bytes.length, sha256: sha256(bytes) });
      return;
    }
    entries.push(entry);
  };
  visit(start, relative === '.' ? '.' : relative.split(path.sep).join('/'));
  return entries.sort((left, right) => left.path.localeCompare(right.path));
}

function changedPaths(before, after) {
  const beforeByPath = new Map(before.map((entry) => [entry.path, entry]));
  const afterByPath = new Map(after.map((entry) => [entry.path, entry]));
  const paths = [...new Set([...beforeByPath.keys(), ...afterByPath.keys()])].sort();
  return paths.filter(
    (relative) => JSON.stringify(beforeByPath.get(relative)) !== JSON.stringify(afterByPath.get(relative))
  );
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

function normalizeFixturePaths(value, fixtureRoot) {
  if (typeof value === 'string') return value.split(fixtureRoot).join('<fixture-root>');
  if (Array.isArray(value)) return value.map((child) => normalizeFixturePaths(child, fixtureRoot));
  if (value && typeof value === 'object') {
    for (const [key, child] of Object.entries(value)) {
      value[key] = normalizeFixturePaths(child, fixtureRoot);
    }
  }
  return value;
}

function fixtureEnvironment(fixtureRoot) {
  const isolatedHome = path.join(fixtureRoot, 'isolated-home');
  const profileRoot = path.join(fixtureRoot, 'profile');
  const env = {
    ...process.env,
    HOME: isolatedHome,
    USERPROFILE: isolatedHome,
    XDG_CONFIG_HOME: path.join(profileRoot, 'xdg-config'),
    XDG_DATA_HOME: path.join(profileRoot, 'xdg-data'),
    XDG_CACHE_HOME: path.join(profileRoot, 'xdg-cache'),
    XDG_STATE_HOME: path.join(profileRoot, 'xdg-state'),
    APPDATA: path.join(profileRoot, 'AppData', 'Roaming'),
    LOCALAPPDATA: path.join(profileRoot, 'AppData', 'Local'),
  };
  if (process.platform === 'win32') {
    const parsedHome = path.parse(isolatedHome);
    env.HOMEDRIVE = parsedHome.root.replace(/[\\/]+$/u, '');
    env.HOMEPATH = path.relative(parsedHome.root, isolatedHome);
  }
  return env;
}

function runPowerShell(target, operation) {
  if (process.platform !== 'win32') throw new Error('Windows attributes need a Windows host');
  const command =
    operation === 'clear'
      ? '$p=$env:IYERIS_PERMISSION_TARGET; $i=Get-Item -LiteralPath $p -Force; $m=[IO.FileAttributes]::ReadOnly -bor [IO.FileAttributes]::Hidden -bor [IO.FileAttributes]::System; $i.Attributes=$i.Attributes -band (-bnot $m); "ok"'
      : '$p=$env:IYERIS_PERMISSION_TARGET; $i=Get-Item -LiteralPath $p -Force; [pscustomobject]@{ReadOnly=[bool]($i.Attributes -band [IO.FileAttributes]::ReadOnly);Hidden=[bool]($i.Attributes -band [IO.FileAttributes]::Hidden);System=[bool]($i.Attributes -band [IO.FileAttributes]::System);Raw=[string]$i.Attributes}|ConvertTo-Json -Compress';
  const result = spawnSync('powershell.exe', ['-NoProfile', '-NonInteractive', '-Command', command], {
    cwd: workspaceRoot,
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout: 15_000,
    env: { ...process.env, IYERIS_PERMISSION_TARGET: target },
  });
  if (result.error || result.status !== 0) {
    throw new Error(
      `PowerShell ${operation} failed: ${result.error?.message ?? result.stderr ?? result.status}`
    );
  }
  if (operation === 'clear') return null;
  const lines = result.stdout.trim().split(/\r?\n/u);
  let attributes;
  try {
    attributes = JSON.parse(lines.at(-1));
  } catch (error) {
    throw new Error(`PowerShell attribute proof was invalid JSON: ${error.message}`, { cause: error });
  }
  const other = String(attributes.Raw ?? '')
    .split(',')
    .map((value) => value.trim())
    .filter((value) => value && !['ReadOnly', 'Hidden', 'System'].includes(value))
    .sort();
  return {
    readonly: attributes.ReadOnly === true,
    hidden: attributes.Hidden === true,
    system: attributes.System === true,
    other,
  };
}

function appFileState(target, allowFinalSymlink = false, readableHandle = null) {
  const stats = fs.lstatSync(target);
  const type = stats.isSymbolicLink()
    ? 'symlink'
    : stats.isDirectory()
      ? 'directory'
      : stats.isFile()
        ? 'file'
        : 'other';
  let bytes = null;
  if (type === 'file') {
    if (readableHandle !== null) {
      const heldStats = fs.fstatSync(readableHandle);
      if (
        (stats.dev > 0 && heldStats.dev !== stats.dev) ||
        (stats.ino > 0 && heldStats.ino !== stats.ino)
      ) {
        throw new Error('Retained read handle no longer matches the current permission target identity');
      }
      bytes = readOpenFile(readableHandle);
    } else {
      bytes = fs.readFileSync(target);
    }
  }
  if (type === 'symlink' && !allowFinalSymlink) {
    throw new Error(`Permission target is unexpectedly a symlink: ${target}`);
  }
  return {
    type,
    ...(process.platform === 'win32' ? {} : { mode: stats.mode & 0o7777 }),
    ...(stats.dev > 0 ? { dev: stats.dev } : {}),
    ...(stats.ino > 0 ? { ino: stats.ino } : {}),
    ...(bytes ? { bytes: bytes.length, sha256: sha256(bytes) } : {}),
    ...(type === 'symlink' ? { linkTarget: fs.readlinkSync(target) } : {}),
  };
}

function prepareFixture(root, scenario) {
  const setup = spawnSync(process.execPath, [prepareScript, root, scenario.fixtureName], {
    cwd: workspaceRoot,
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout: 30_000,
    maxBuffer: maxOutputBytes,
  });
  if (setup.error || setup.status !== 0) {
    throw new Error(`Fixture setup failed: ${setup.error?.message ?? setup.stderr ?? setup.status}`);
  }
  const isolatedHome = path.join(root, 'isolated-home');
  const documents = path.join(isolatedHome, 'Documents');
  const downloads = path.join(isolatedHome, 'Downloads');
  const profile = path.join(root, 'profile', 'settings.v4.json');
  const readme = path.join(documents, 'readme.txt');
  const download = path.join(downloads, 'download.txt');
  const project = path.join(documents, 'Project');
  const nested = path.join(project, 'nested.txt');
  const readableHandles = new Map();

  if (process.platform !== 'win32') {
    fs.chmodSync(readme, scenario.target === 'isolated-home/Documents/readme.txt' ? scenario.initialMode : 0o644);
    fs.chmodSync(download, scenario.target === 'isolated-home/Downloads/download.txt' ? scenario.initialMode : 0o644);
    fs.chmodSync(project, scenario.target === 'isolated-home/Documents/Project' ? scenario.initialMode : 0o755);
    fs.chmodSync(nested, 0o640);
  }

  if (scenario.target === 'isolated-home/Documents/replacement-target.txt') {
    const original = Buffer.from(scenario.bytesBefore);
    fs.writeFileSync(path.join(documents, 'replacement-target.txt'), original, { flag: 'wx', mode: 0o644 });
    if (process.platform !== 'win32') fs.chmodSync(path.join(documents, 'replacement-target.txt'), scenario.initialMode);
  }
  if (scenario.target === 'isolated-home/Documents/permissions-zero-mode.txt') {
    const zeroModePath = path.join(documents, 'permissions-zero-mode.txt');
    fs.writeFileSync(zeroModePath, Buffer.from(scenario.bytesBefore), { flag: 'wx', mode: 0o644 });
    const handle = fs.openSync(zeroModePath, 'r');
    readableHandles.set(zeroModePath, handle);
    fs.chmodSync(zeroModePath, scenario.initialMode);
  }
  if (scenario.symlink) {
    const link = safePath(root, scenario.symlink, 'Permission symlink path');
    requireFixtureAncestors(root, path.dirname(link));
    fs.symlinkSync(scenario.symlinkTarget, link);
  }

  if (scenario.dualPane) {
    const settings = JSON.parse(fs.readFileSync(profile, 'utf8'));
    settings.dualPaneEnabled = true;
    settings.activePane = 'right';
    settings.dualPanePath = downloads;
    settings.startupPath = path.join(isolatedHome, 'Documents');
    fs.writeFileSync(profile, `${JSON.stringify(settings, null, 2)}\n`);
  }

  if (scenario.platform === 'windows') {
    const target = safePath(root, scenario.target, 'Windows permission target');
    requireFixtureAncestors(root, target);
    runPowerShell(target, 'clear');
    const settings = JSON.parse(fs.readFileSync(profile, 'utf8'));
    settings.showHiddenFiles = true;
    fs.writeFileSync(profile, `${JSON.stringify(settings, null, 2)}\n`);
  }
  return { readableHandles };
}

function replaceWithFreshFile(root, scenario, state) {
  const target = safePath(root, scenario.target, 'Replacement target');
  requireFixtureAncestors(root, target);
  if (!state || state.type !== 'file' || state.sha256 !== sha256(Buffer.from(scenario.bytesBefore))) {
    throw new Error('Replacement race did not start from the expected regular file bytes');
  }
  const backup = safePath(root, '.permission-original-retained', 'Replacement backup');
  if (fs.existsSync(backup)) throw new Error('Replacement backup path already exists');
  const oldHandle = fs.openSync(target, 'r');
  fs.renameSync(target, backup);
  fs.writeFileSync(target, Buffer.from(scenario.replacementBytes), { flag: 'wx', mode: 0o644 });
  if (process.platform !== 'win32') fs.chmodSync(target, scenario.initialMode);
  const replacementState = appFileState(target);
  const originalState = appFileState(backup);
  if (
    replacementState.type !== 'file' ||
    replacementState.sha256 !== sha256(Buffer.from(scenario.replacementBytes)) ||
    replacementState.mode !== scenario.initialMode ||
    (state.dev > 0 && replacementState.dev === state.dev && replacementState.ino === state.ino) ||
    originalState.sha256 !== sha256(Buffer.from(scenario.bytesBefore))
  ) {
    fs.closeSync(oldHandle);
    throw new Error('Replacement file did not have distinct identity and exact expected bytes/mode');
  }
  return { backup, oldHandle, replacementState };
}

async function runApp(appPath, fixtureRoot, scenario, outputRoot, onMarker) {
  const scriptPath = path.join(scriptDirectory, scenario.script);
  const treePath = path.join(outputRoot, `${scenario.name}.json`);
  const pngPath = scenario.captureAtSize
    ? path.join(outputRoot, `${scenario.name}.png`)
    : null;
  fs.rmSync(treePath, { force: true });
  if (pngPath) fs.rmSync(pngPath, { force: true });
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
    ...(scenario.captureAtSize ? ['--size', scenario.captureAtSize, '--snap', pngPath] : []),
    '--iyeris-fixture-root',
    fixtureRoot,
  ];
  const child = spawn(appPath, args, {
    cwd: workspaceRoot,
    env: fixtureEnvironment(fixtureRoot),
    shell: false,
    windowsHide: true,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let stdout = '';
  let stderr = '';
  let stdoutRemainder = '';
  let outputError = null;
  let markerError = null;
  let timedOut = false;
  const markers = { done: 0, replacement: 0 };
  const timeout = setTimeout(() => {
    timedOut = true;
    child.kill('SIGTERM');
  }, scenario.timeoutMs ?? runTimeoutMs);
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  const inspectLine = (line) => {
    if (line.startsWith(donePrefix)) markers.done += 1;
    if (line.startsWith(replacementReadyPrefix)) {
      markers.replacement += 1;
      if (markers.replacement > 1) {
        markerError = new Error('Replacement-ready Rune mark was emitted more than once');
        child.kill('SIGTERM');
        return;
      }
      try {
        onMarker?.('replacement', line);
      } catch (error) {
        markerError = error;
        child.kill('SIGTERM');
      }
    }
  };
  const processOutput = (chunk) => {
    stdout += chunk;
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      outputError = new Error('Permission fixture app output exceeded its 8 MiB limit');
      child.kill('SIGTERM');
      return;
    }
    const lines = `${stdoutRemainder}${chunk}`.split(/\r?\n/u);
    stdoutRemainder = lines.pop() ?? '';
    for (const line of lines) {
      inspectLine(line);
      if (markerError) return;
    }
  };
  child.stdout.on('data', processOutput);
  child.stderr.on('data', (chunk) => {
    stderr += chunk;
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      outputError = new Error('Permission fixture app output exceeded its 8 MiB limit');
      child.kill('SIGTERM');
    }
  });

  const result = await new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', (code, signal) => resolve({ code, signal }));
  }).finally(() => clearTimeout(timeout));
  if (stdoutRemainder) inspectLine(stdoutRemainder);
  if (outputError) throw outputError;
  if (markerError) throw markerError;
  const outputEvidence = `stdout tail: ${stdout.slice(-4_000)}; stderr tail: ${stderr.slice(-4_000)}`;
  if (timedOut) throw new Error(`Permission E2E case timed out after ${scenario.timeoutMs ?? runTimeoutMs} ms; ${outputEvidence}`);
  if (result.code !== 0) {
    throw new Error(`App exited with ${result.code ?? result.signal}; ${outputEvidence}`);
  }
  if (markers.done !== 1) {
    throw new Error(`App emitted ${markers.done} completion marks; expected exactly one; ${outputEvidence}`);
  }
  if (scenario.replacementMarker && markers.replacement !== 1) {
    throw new Error(`App emitted ${markers.replacement} replacement-ready marks; expected one; ${outputEvidence}`);
  }

  let tree;
  try {
    tree = JSON.parse(fs.readFileSync(treePath, 'utf8'));
  } catch (error) {
    throw new Error(`Renderer tree is missing or invalid: ${error.message}`, { cause: error });
  }
  return { tree, treePath, pngPath, stdout, stderr, exitCode: result.code, markers };
}

function checkGeometry(tree, scenario, failures) {
  if (!scenario.visibleKeys?.length) return [];
  const accessibility = tree?.accessibility;
  const rootBounds = accessibility?.bounds;
  const panelKey = scenario.name.includes('properties')
    ? 'property-permissions-section'
    : 'inspector-permissions-section';
  const panel = findKey(accessibility, panelKey);
  const panelBounds = panel?.bounds;
  const valid = (bounds) => Array.isArray(bounds) && bounds.length === 4 && bounds.every(Number.isFinite) && bounds[2] > 0 && bounds[3] > 0;
  const result = [];
  if (!valid(rootBounds)) failures.push('narrow viewport accessibility root has no usable bounds');
  if (!valid(panelBounds)) failures.push(`${panelKey} has no usable bounds`);
  for (const key of scenario.visibleKeys) {
    const node = findKey(accessibility, key);
    const bounds = node?.bounds;
    const insidePanel =
      valid(bounds) &&
      valid(panelBounds) &&
      bounds[0] >= panelBounds[0] &&
      bounds[1] >= panelBounds[1] &&
      bounds[0] + bounds[2] <= panelBounds[0] + panelBounds[2] + 0.5 &&
      bounds[1] + bounds[3] <= panelBounds[1] + panelBounds[3] + 0.5;
    const insideViewport =
      valid(bounds) &&
      valid(rootBounds) &&
      bounds[0] >= rootBounds[0] &&
      bounds[1] >= rootBounds[1] &&
      bounds[0] + bounds[2] <= rootBounds[0] + rootBounds[2] + 0.5 &&
      bounds[1] + bounds[3] <= rootBounds[1] + rootBounds[3] + 0.5;
    result.push({ key, bounds: bounds ?? null, insidePanel, insideViewport });
    if (!insidePanel) failures.push(`${key} is clipped or outside ${panelKey}`);
    if (!insideViewport) failures.push(`${key} is outside the 800x500 viewport`);
  }
  return result;
}

function checkTree(tree, scenario, failures) {
  const accessibility = tree?.accessibility;
  if (!accessibility) {
    failures.push('renderer tree has no accessibility root');
    return { presentKeys: [], values: {}, geometry: [] };
  }
  const presentKeys = [];
  for (const key of scenario.requiredKeys ?? []) {
    if (findKey(accessibility, key)) presentKeys.push(key);
    else failures.push(`required accessibility key is missing: ${key}`);
  }
  for (const key of scenario.absentKeys ?? []) {
    if (findKey(accessibility, key)) failures.push(`unexpected accessibility key remains: ${key}`);
  }
  const states = {};
  for (const expectation of scenario.statesContain ?? []) {
    const node = findKey(accessibility, expectation.key);
    states[expectation.key] = node?.states ?? [];
    if (!node?.states?.includes(expectation.state)) {
      failures.push(`${expectation.key} does not expose expected state ${expectation.state}`);
    }
  }
  const values = {};
  const invalid = {};
  for (const expectation of scenario.valuesEqual ?? []) {
    const node = findKey(accessibility, expectation.key);
    values[expectation.key] = node?.value ?? null;
    if (node?.value !== expectation.equals) {
      failures.push(`${expectation.key} value is ${JSON.stringify(node?.value)}, expected ${JSON.stringify(expectation.equals)}`);
    }
  }
  for (const key of scenario.invalidKeys ?? []) {
    const node = findKey(accessibility, key);
    const invalidState = Boolean(
      node?.invalid === true ||
        node?.attributes?.['aria-invalid'] === 'true' ||
        node?.states?.includes('invalid') ||
        node?.states?.includes('invalid-entry')
    );
    invalid[key] = invalidState;
    if (!invalidState) failures.push(`${key} does not expose invalid-octal accessibility state`);
  }
  const geometry = checkGeometry(tree, scenario, failures);
  return { presentKeys, states, values, invalid, geometry };
}

function compareWindowsAttributes(target, scenario, beforeBytes, beforeAttributes, failures) {
  const afterAttrs = runPowerShell(target, 'read');
  const afterBytes = fs.readFileSync(target);
  if (!afterBytes.equals(beforeBytes)) failures.push('Windows attribute edit changed target bytes');
  const expected = scenario.attributes;
  for (const key of ['readonly', 'hidden', 'system']) {
    if (afterAttrs[key] !== expected[key]) {
      failures.push(`Windows ${key} attribute is ${afterAttrs[key]}, expected ${expected[key]}`);
    }
  }
  if (JSON.stringify(afterAttrs.other) !== JSON.stringify(beforeAttributes.other)) {
    failures.push(`Windows unrelated file attributes changed from ${JSON.stringify(beforeAttributes.other)} to ${JSON.stringify(afterAttrs.other)}`);
  }
  return { after: afterAttrs, bytesUnchanged: afterBytes.equals(beforeBytes) };
}

async function runCase(appPath, scenario, outputRoot, fixtureRunRoot, phase) {
  const failures = [];
  const evidence = {
    name: scenario.name,
    phase,
    platform: process.platform,
    status: 'failed',
    skipped: false,
    failures,
  };
  if ((scenario.platform === 'windows') !== (process.platform === 'win32')) {
    evidence.status = 'skipped';
    evidence.skipped = true;
    evidence.skipReason = scenario.platform === 'windows'
      ? 'Windows-native file attributes require a Windows host'
      : 'POSIX mode bits require a Unix host';
    return evidence;
  }

  const fixtureRoot = fs.mkdtempSync(path.join(fixtureRunRoot, `${scenario.name.replace(/[^a-z0-9-]/giu, '-')}-`));
  evidence.fixtureRoot = path.relative(outputRoot, fixtureRoot).split(path.sep).join('/');
  let replacementReceipt = null;
  let replacementHandle = null;
  const readableHandles = new Map();
  let runResult = null;
  try {
    const fixtureSetup = prepareFixture(fixtureRoot, scenario);
    for (const [filePath, handle] of fixtureSetup.readableHandles) readableHandles.set(filePath, handle);
    const target = safePath(fixtureRoot, scenario.target, 'Permission target');
    requireFixtureAncestors(fixtureRoot, target, Boolean(scenario.symlink));
    const targetHandle = readableHandles.get(target) ?? null;
    const initialTarget = appFileState(target, Boolean(scenario.symlink), targetHandle);
    evidence.targetPath = scenario.target;
    evidence.before = initialTarget;
    if (scenario.bytesBefore && initialTarget.sha256 !== sha256(Buffer.from(scenario.bytesBefore))) {
      throw new Error('Fixture target bytes do not match the expected original bytes');
    }
    if (scenario.symlink) {
      const link = safePath(fixtureRoot, scenario.symlink, 'Permission symlink path');
      const linkState = appFileState(link, true);
      evidence.symlinkBefore = { path: scenario.symlink, ...linkState };
      if (linkState.type !== 'symlink' || linkState.linkTarget !== scenario.symlinkTarget) {
        throw new Error('Fixture symlink does not match the expected link target');
      }
    } else if (initialTarget.type !== 'file' && initialTarget.type !== 'directory') {
      throw new Error(`Target must be a regular file or directory, got ${initialTarget.type}`);
    }
    if (scenario.platform === 'posix' && initialTarget.mode !== scenario.initialMode) {
      if (scenario.initialMode & 0o7000) {
        evidence.status = 'skipped';
        evidence.skipped = true;
        evidence.skipReason = `Host filesystem did not retain seeded special bits: got 0${initialTarget.mode.toString(8)}, expected 0${scenario.initialMode.toString(8)}`;
        return evidence;
      }
      throw new Error(`Seeded target mode is 0${initialTarget.mode.toString(8)}, expected 0${scenario.initialMode.toString(8)}`);
    }
    let initialBytes = null;
    if (scenario.platform === 'windows') {
      evidence.attributesBefore = runPowerShell(target, 'read');
      if (evidence.attributesBefore.readonly || evidence.attributesBefore.hidden || evidence.attributesBefore.system) {
        throw new Error('Windows target did not start with ReadOnly/Hidden/System cleared');
      }
      initialBytes = fs.readFileSync(target);
      evidence.targetBytesBefore = { length: initialBytes.length, sha256: sha256(initialBytes) };
    }
    if (scenario.requestedMode !== undefined) {
      evidence.requestedMode = `0${scenario.requestedMode.toString(8)}`;
      evidence.expectedMode = `0${scenario.expectedMode.toString(8)}`;
    }

    const home = path.join(fixtureRoot, 'isolated-home');
    const beforeTree = snapshotTree(home, '.', readableHandles);
    evidence.beforeTree = beforeTree;
    runResult = await runApp(appPath, fixtureRoot, scenario, outputRoot, (marker) => {
      if (marker === 'replacement' && scenario.replacementMarker) {
        replacementReceipt = replaceWithFreshFile(fixtureRoot, scenario, initialTarget);
        replacementHandle = replacementReceipt.oldHandle;
        evidence.replacement = {
          before: initialTarget,
          current: replacementReceipt.replacementState,
          originalRetainedOutsideHome: path.relative(fixtureRoot, replacementReceipt.backup).split(path.sep).join('/'),
        };
      }
    });
    evidence.exitCode = runResult.exitCode;
    evidence.markers = runResult.markers;
    evidence.stdoutTail = runResult.stdout.slice(-40_000);
    evidence.stderrTail = runResult.stderr.slice(-40_000);
    const treeCheck = checkTree(runResult.tree, scenario, failures);
    evidence.ui = treeCheck;
    normalizeFixturePaths(runResult.tree, fixtureRoot);
    fs.writeFileSync(runResult.treePath, `${JSON.stringify(runResult.tree, null, 2)}\n`);
    evidence.treeArtifact = path.basename(runResult.treePath);

    if (scenario.captureAtSize) {
      let image;
      try {
        image = decodeRgbaPng(fs.readFileSync(runResult.pngPath));
      } catch (error) {
        failures.push(`narrow viewport screenshot is missing or invalid: ${error.message}`);
      }
      if (image) {
        evidence.screenshot = { artifact: path.basename(runResult.pngPath), width: image.width, height: image.height };
        const [width, height] = scenario.captureAtSize.split('x').map(Number);
        if (![width, width * 2].includes(image.width) || ![height, height * 2].includes(image.height)) {
          failures.push(`screenshot dimensions ${image.width}x${image.height} do not match ${scenario.captureAtSize} at 1x/2x scale`);
        }
      }
    }

    const afterTree = snapshotTree(home, '.', readableHandles);
    evidence.afterTree = afterTree;
    const differences = changedPaths(beforeTree, afterTree);
    evidence.changedPaths = differences;
    const targetRelative = path.relative(home, target).split(path.sep).join('/');
    const expectedChangedPaths = scenario.replacementMarker ? [targetRelative] :
      scenario.expectedMode !== undefined && scenario.expectedMode !== scenario.initialMode
        ? [targetRelative]
        : scenario.attributes || scenario.expectedMode === scenario.initialMode || scenario.symlink
          ? []
          : [];
    evidence.expectedChangedPaths = expectedChangedPaths;
    if (JSON.stringify(differences) !== JSON.stringify(expectedChangedPaths)) {
      failures.push(`fixture changed paths are ${JSON.stringify(differences)}, expected ${JSON.stringify(expectedChangedPaths)}`);
    }

    const afterTarget = appFileState(target, Boolean(scenario.symlink), targetHandle);
    evidence.after = afterTarget;
    if (scenario.symlink) {
      const link = safePath(fixtureRoot, scenario.symlink, 'Permission symlink path');
      const linkAfter = appFileState(link, true);
      evidence.symlinkAfter = linkAfter;
      if (
        linkAfter.type !== evidence.symlinkBefore.type ||
        linkAfter.mode !== evidence.symlinkBefore.mode ||
        linkAfter.dev !== evidence.symlinkBefore.dev ||
        linkAfter.ino !== evidence.symlinkBefore.ino ||
        linkAfter.linkTarget !== evidence.symlinkBefore.linkTarget
      ) {
        failures.push('selected symlink identity, mode, or link destination changed');
      }
      if (afterTarget.mode !== scenario.expectedMode) {
        failures.push(`symlink target mode is 0${afterTarget.mode.toString(8)}, expected 0${scenario.expectedMode.toString(8)}`);
      }
      if (afterTarget.sha256 !== initialTarget.sha256) failures.push('symlink target bytes changed');
    } else if (scenario.platform === 'posix') {
      if (afterTarget.mode !== scenario.expectedMode) {
        failures.push(`target mode is 0${afterTarget.mode.toString(8)}, expected 0${scenario.expectedMode.toString(8)}`);
      }
      if (
        initialTarget.type === 'file' &&
        !scenario.replacementMarker &&
        afterTarget.sha256 !== initialTarget.sha256
      ) {
        failures.push('target file bytes changed during permission editing');
      }
      if (scenario.replacementMarker) {
        if (afterTarget.sha256 !== sha256(Buffer.from(scenario.replacementBytes))) {
          failures.push('replacement target bytes changed during stale permission apply');
        }
        if (afterTarget.mode !== scenario.initialMode) {
          failures.push(`replacement target mode is 0${afterTarget.mode.toString(8)}, expected original 0${scenario.initialMode.toString(8)}`);
        }
        if (replacementReceipt) {
          const originalRetained = appFileState(replacementReceipt.backup);
          evidence.originalRetainedAfter = originalRetained;
          if (
            originalRetained.type !== 'file' ||
            originalRetained.sha256 !== sha256(Buffer.from(scenario.bytesBefore)) ||
            originalRetained.mode !== scenario.initialMode
          ) {
            failures.push('retained original file changed after the stale permission apply');
          }
        } else {
          failures.push('replacement race did not occur before Apply');
        }
      }
    } else if (scenario.platform === 'windows') {
      evidence.attributesAfter = compareWindowsAttributes(
        target,
        scenario,
        initialBytes,
        evidence.attributesBefore,
        failures
      ).after;
    }

    if (scenario.platform === 'posix' && scenario.expectedMode !== undefined && !scenario.symlink && !scenario.replacementMarker) {
      const descendantsOrSiblingsChanged = differences.filter((relative) => relative !== targetRelative);
      evidence.onlyTargetChanged =
        (scenario.expectedMode === scenario.initialMode && differences.length === 0) ||
        (scenario.expectedMode !== scenario.initialMode && differences.length === 1 && differences[0] === targetRelative);
      if (descendantsOrSiblingsChanged.length > 0) {
        failures.push(`non-target fixture paths changed: ${descendantsOrSiblingsChanged.join(', ')}`);
      }
      if (!evidence.onlyTargetChanged) failures.push('permission edit did not isolate its mutation to the selected target');
    }

    evidence.status = failures.length === 0 ? 'passed' : 'failed';
    evidence.ok = failures.length === 0;
    return evidence;
  } catch (error) {
    failures.push(error.message);
    evidence.status = 'failed';
    evidence.ok = false;
    return evidence;
  } finally {
    if (replacementHandle !== null) fs.closeSync(replacementHandle);
    for (const handle of readableHandles.values()) fs.closeSync(handle);
  }
}

function writeArtifact(outputRoot, reportPath, artifact) {
  fs.mkdirSync(outputRoot, { recursive: true });
  fs.writeFileSync(reportPath, `${JSON.stringify(artifact, null, 2)}\n`);
}

async function main() {
  if (!appArgument || !outputRootArgument) {
    throw new Error('Expected app binary, artifact directory, optional case-name prefix, and phase');
  }
  const appPath = path.resolve(appArgument);
  const outputRoot = path.resolve(outputRootArgument);
  fs.mkdirSync(outputRoot, { recursive: true });
  const rootStat = fs.lstatSync(outputRoot);
  if (!rootStat.isDirectory() || rootStat.isSymbolicLink()) {
    throw new Error('Permission fixture output directory must be a real directory');
  }
  const appStat = fs.statSync(appPath);
  if (!appStat.isFile()) throw new Error(`App binary is not a file: ${appPath}`);
  if (process.platform !== 'win32' && (appStat.mode & 0o111) === 0) {
    throw new Error(`App binary is not executable: ${appPath}`);
  }
  if (!['integrated', 'prefeature-red'].includes(phaseArgument)) {
    throw new Error(`Unsupported permission fixture phase: ${phaseArgument}`);
  }
  const selectedScenarios = permissionEditCases.filter(
    (scenario) => !filterArgument || scenario.name.startsWith(filterArgument)
  );
  const scenarios = selectedScenarios.filter(
    (scenario) => (scenario.platform === 'windows') === (process.platform === 'win32')
  );
  const reportPath = path.join(outputRoot, 'browser-permission-edit-artifact.json');
  fs.rmSync(reportPath, { force: true });
  const fixtureParent = path.join(outputRoot, 'permission-edit-fixtures');
  fs.mkdirSync(fixtureParent, { recursive: true });
  requireRealDirectory(fixtureParent, 'Permission fixture parent');
  const fixtureRunRoot = fs.mkdtempSync(path.join(fixtureParent, 'run-'));
  const artifact = {
    schema: 1,
    phase: phaseArgument,
    appBinary: appPath,
    appBinarySha256: sha256(fs.readFileSync(appPath)),
    platform: process.platform,
    fixtureRunRoot: path.relative(outputRoot, fixtureRunRoot).split(path.sep).join('/'),
    plannedButNotRun: selectedScenarios
      .filter((scenario) => !scenarios.includes(scenario))
      .map((scenario) => ({
        name: scenario.name,
        platform: scenario.platform,
        reason: scenario.platform === 'windows'
          ? 'Windows-native fixture runs only on Windows'
          : 'POSIX permission fixture runs only on macOS/Linux',
      })),
    cases: [],
    ok: false,
  };
  try {
    if (selectedScenarios.length === 0) throw new Error(`No permission-edit cases matched filter ${filterArgument}`);
    if (scenarios.length === 0) {
      throw new Error(`No permission-edit cases for this platform matched filter ${filterArgument}`);
    }
    for (const scenario of scenarios) {
      const evidence = await runCase(appPath, scenario, outputRoot, fixtureRunRoot, phaseArgument);
      artifact.cases.push(evidence);
      const status = evidence.skipped ? 'SKIPPED' : evidence.ok ? 'PASS' : 'FAIL';
      process.stdout.write(`${status} ${evidence.name}${evidence.skipReason ? `: ${evidence.skipReason}` : ''}\n`);
      for (const failure of evidence.failures ?? []) process.stderr.write(`  ${failure}\n`);
    }
    artifact.ok = artifact.cases.every((scenario) => scenario.ok || scenario.skipped);
  } catch (error) {
    artifact.failures = [error.message];
    process.stderr.write(`${error.message}\n`);
  } finally {
    writeArtifact(outputRoot, reportPath, artifact);
  }
  process.stdout.write(`Permission E2E artifact: ${reportPath}\n`);
  if (!artifact.ok) process.exitCode = 1;
}

main().catch((error) => {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
});
