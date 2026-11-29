// Real macOS New Window E2E. The failure inventory was written before this runner.
// Native windows are driven through Rune's live app/window handles and enumerated by PID.
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import process from 'node:process';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';

const scriptDirectory = path.dirname(fileURLToPath(import.meta.url));
const repositoryRoot = path.resolve(scriptDirectory, '../../..');
const helperSource = path.join(scriptDirectory, 'native-window-host.swift');
const specPath = path.join(scriptDirectory, 'native-window-fixture.json');
const e2eDirectory = path.join(repositoryRoot, 'target/e2e');
const helperPath = path.join(e2eDirectory, 'native-window-host');
const artifactArgument = process.argv.find((argument) => argument.startsWith('--artifact='));
const runStamp = new Date().toISOString().replace(/[:.]/g, '-');
const artifactPath = artifactArgument
  ? path.resolve(artifactArgument.slice('--artifact='.length))
  : path.join(e2eDirectory, `native-window-artifact-${runStamp}.json`);
const failures = [];
const events = [];
const fixtureEvents = [];
const nativeKeyById = new Map();
const liveByKey = new Map();
const lastPathByKey = new Map();
let commandSequence = 0;
let child = null;
let fixtureRoot = null;
let stdout = '';
let stderr = '';
let stdoutRemainder = '';
let stderrRemainder = '';
let childExit = null;
let settingsBefore = null;
let settingsAfter = null;
let iyerisGitHead = null;
let runeRevision = null;
let sourceHashes = {};
let appBinaryPath = null;
let fixtureModeConfirmed = false;
let supportProbe = null;
let axKeyboardFocusGate = { status: 'not-run', signal: null, reason: null };
let appActivationGate = { status: 'not-run', activationReturned: null, processDetails: null, reason: null };
let nativeLifecycleStatus = 'not-run';
let nativeFocusGateStatus = 'not-run';
let nativeFocusGateReason = null;
let nativeCloseGateStatus = 'pending';
let nativeCloseGateReason = null;

function record(id, details = {}) {
  events.push({ id, at: new Date().toISOString(), ...details });
}

function runSync(command, args, options = {}) {
  const result = spawnSync(command, args, {
    cwd: repositoryRoot,
    encoding: 'utf8',
    shell: false,
    windowsHide: true,
    maxBuffer: 16 * 1024 * 1024,
    ...options,
  });
  if (result.error) throw result.error;
  return result;
}

function hashFile(filePath) {
  return createHash('sha256').update(fs.readFileSync(filePath)).digest('hex');
}

function buildInputs() {
  if (process.platform !== 'darwin') throw new Error('Native New Window fixture requires macOS');
  const metadata = runSync('cargo', ['metadata', '--locked', '--format-version=1', '--no-deps'], { timeout: 20_000 });
  if (metadata.status !== 0) throw new Error(`cargo metadata failed with ${metadata.status ?? metadata.signal}`);
  let targetDirectory;
  try {
    targetDirectory = JSON.parse(metadata.stdout).target_directory;
  } catch (error) {
    throw new Error(`cargo metadata returned invalid JSON: ${error.message}`);
  }
  if (typeof targetDirectory !== 'string' || targetDirectory.length === 0) throw new Error('cargo metadata omitted target_directory');
  appBinaryPath = path.join(targetDirectory, 'release/iyeris-app');
  const build = runSync('cargo', ['build', '--release', '--locked', '-p', 'iyeris-app'], {
    stdio: 'inherit',
    timeout: 15 * 60 * 1000,
  });
  if (build.status !== 0) throw new Error(`cargo build failed with ${build.status ?? build.signal}`);
  if (!fs.statSync(appBinaryPath).isFile()) throw new Error(`App binary is not a regular file: ${appBinaryPath}`);

  fs.mkdirSync(path.dirname(helperPath), { recursive: true });
  const helper = runSync('swiftc', [
    '-module-cache-path', path.join(e2eDirectory, 'swift-module-cache'),
    '-O', helperSource, '-o', helperPath,
  ], { stdio: 'inherit', timeout: 120_000 });
  if (helper.status !== 0) throw new Error(`Swift host helper compile failed with ${helper.status ?? helper.signal}`);

  // This is a side-effect-free Rune CLI capability query. It must pass before any visible launch.
  supportProbe = runSync(appBinaryPath, ['--list-scenes', '--iyeris-native-window-fixture-check']);
  if (supportProbe.status !== 0 || supportProbe.stdout.trim() !== 'IYERIS_NATIVE_WINDOW_FIXTURE_SUPPORTED_V1') {
    throw new Error(
      `built app failed the side-effect-free native fixture probe: exit=${supportProbe.status ?? supportProbe.signal}, stdout=${JSON.stringify(supportProbe.stdout.trim())}, stderr=${JSON.stringify(supportProbe.stderr.trim())}`
    );
  }

  const rev = runSync('git', ['rev-parse', 'HEAD']);
  if (rev.status === 0) iyerisGitHead = rev.stdout.trim();
  const lock = fs.readFileSync(path.join(repositoryRoot, 'Cargo.lock'), 'utf8');
  runeRevision = lock.match(/\[\[package\]\]\r?\nname = "rune"\r?\nversion = "[^"]+"\r?\nsource = "git\+https:\/\/github\.com\/anomalyco\/rune\?rev=([0-9a-f]{40})#/)?.[1] ?? null;
  if (!runeRevision) throw new Error('Could not identify the pinned Rune revision in Cargo.lock');
  sourceHashes = Object.fromEntries([
    'Cargo.toml',
    'Cargo.lock',
    'crates/iyeris-app/Cargo.toml',
    'crates/iyeris-core/Cargo.toml',
    'crates/iyeris-app/src/main.rs',
    'crates/iyeris-app/src/shell.rs',
    'crates/iyeris-app/src/shell_windows.rs',
    'crates/iyeris-app/src/shell_shortcuts.rs',
    'crates/iyeris-app/src/shell_command_palette.rs',
    'crates/iyeris-core/src/settings_v4.rs',
    'crates/iyeris-core/src/settings_v4_types.rs',
    'crates/iyeris-core/src/settings_v4_home.rs',
    'crates/iyeris-core/src/settings_v4_sanitize.rs',
    'crates/iyeris-app/scripts/native-window-fixture.json',
    'crates/iyeris-app/scripts/native-window-failure-modes.md',
    'crates/iyeris-app/scripts/native-window-host.swift',
    'crates/iyeris-app/scripts/run-native-window-fixture.mjs',
  ].map((relativePath) => [relativePath, hashFile(path.join(repositoryRoot, relativePath))]));
  return appBinaryPath;
}

function prepareFixture() {
  fs.mkdirSync(path.dirname(artifactPath), { recursive: true });
  fixtureRoot = fs.realpathSync(fs.mkdtempSync(path.join(os.tmpdir(), 'iyeris-native-window-')));
  const tempRoot = fs.realpathSync(os.tmpdir());
  if (!fixtureRoot.startsWith(`${tempRoot}${path.sep}`)) {
    throw new Error(`fixture root is not a child of the system temp directory: ${fixtureRoot}`);
  }
  fs.mkdirSync(path.join(fixtureRoot, 'profile'), { recursive: true });
  fs.mkdirSync(path.join(fixtureRoot, 'isolated-home'), { recursive: true });
  for (const name of ['A', 'B', 'C']) {
    const directory = path.join(fixtureRoot, 'isolated-home', name);
    fs.mkdirSync(directory, { recursive: true });
    fs.writeFileSync(path.join(directory, `${name}.txt`), `native window fixture ${name}\n`, { flag: 'wx' });
  }
  fs.writeFileSync(path.join(fixtureRoot, '.iyeris-native-window-fixture'), 'IYERIS_NATIVE_WINDOW_FIXTURE_V1\n', { flag: 'wx' });
  fs.writeFileSync(path.join(fixtureRoot, '.iyeris-review-fixture'), 'IYERIS_HOME_REVIEW_FIXTURE_V1\n', { flag: 'wx' });
  fs.writeFileSync(path.join(fixtureRoot, 'control.jsonl'), '', { flag: 'wx' });

  settingsBefore = {
    schemaVersion: 1,
    startupPath: path.join(fixtureRoot, 'isolated-home', 'A'),
    viewMode: 'grid',
    showHiddenFiles: true,
    enableIndexer: false,
    shortcuts: { 'new-window': ['Meta', 'Shift', 'O'] },
  };
  fs.writeFileSync(path.join(fixtureRoot, 'profile', 'settings.v4.json'), `${JSON.stringify(settingsBefore, null, 2)}\n`, { flag: 'wx' });
  fs.writeFileSync(path.join(fixtureRoot, 'profile', 'home-settings.v4.json'), `${JSON.stringify({ schemaVersion: 1 }, null, 2)}\n`, { flag: 'wx' });
}

function processLogLine(line) {
  if (line.includes(`[Window] native fixture root=${fixtureRoot}`)) fixtureModeConfirmed = true;
  const creation = line.match(/\[Window\] created key=(main|iyeris-window-\d+) native=Some\((\d+)\)/);
  if (creation) {
    const key = creation[1];
    const native = Number(creation[2]);
    nativeKeyById.set(native, key);
    liveByKey.set(key, true);
  }
  const prefix = '[WindowFixture] ';
  const offset = line.indexOf(prefix);
  if (offset < 0) return;
  try {
    const event = JSON.parse(line.slice(offset + prefix.length));
    event.receivedAt = new Date().toISOString();
    fixtureEvents.push(event);
    if (event.event === 'created' && typeof event.window_key === 'string') {
      const native = Number(event.native);
      if (!Number.isInteger(native) || native <= 0) {
        failures.push(`Rune created ${event.window_key} without a native CGWindowID`);
      } else {
        nativeKeyById.set(native, event.window_key);
        liveByKey.set(event.window_key, true);
      }
    }
    if (typeof event.window_key === 'string' && typeof event.live === 'boolean') {
      liveByKey.set(event.window_key, event.live);
    }
    if (typeof event.window_key === 'string' && typeof event.path === 'string') {
      lastPathByKey.set(event.window_key, event.path);
    }
  } catch (error) {
    failures.push(`invalid WindowFixture JSON log: ${error.message}: ${line}`);
  }
}

function consumeChunk(which, chunk) {
  if (which === 'stdout') stdout += chunk;
  else stderr += chunk;
  const remainderName = which === 'stdout' ? 'stdoutRemainder' : 'stderrRemainder';
  let combined = `${which === 'stdout' ? stdoutRemainder : stderrRemainder}${chunk}`;
  const lines = combined.split(/\r?\n/);
  const remainder = lines.pop() ?? '';
  if (which === 'stdout') stdoutRemainder = remainder;
  else stderrRemainder = remainder;
  for (const line of lines) processLogLine(line);
  if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > 4 * 1024 * 1024) {
    failures.push('app output exceeded the 4 MiB safety bound');
    child?.kill('SIGTERM');
  }
}

function startApp(appPath) {
  const isolatedHome = path.join(fixtureRoot, 'isolated-user-home');
  const appEnv = {
    ...process.env,
    HOME: isolatedHome,
    XDG_CONFIG_HOME: path.join(isolatedHome, 'config'),
  };
  fs.mkdirSync(appEnv.XDG_CONFIG_HOME, { recursive: true });
  child = spawn(appPath, ['--iyeris-native-window-fixture', fixtureRoot], {
    cwd: repositoryRoot,
    env: appEnv,
    shell: false,
    windowsHide: true,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  child.stdout.on('data', (chunk) => consumeChunk('stdout', chunk));
  child.stderr.on('data', (chunk) => consumeChunk('stderr', chunk));
  child.once('error', (error) => failures.push(`could not start the app process: ${error.message}`));
  child.once('close', (code, signal) => {
    childExit = { code, signal };
    if (stdoutRemainder) processLogLine(stdoutRemainder);
    if (stderrRemainder) processLogLine(stderrRemainder);
  });
}

function callHost(...args) {
  const result = runSync(helperPath, args.map(String), { timeout: 10_000 });
  if (result.status !== 0) {
    throw new Error(result.stderr.trim() || `host helper exited ${result.status ?? result.signal}`);
  }
  try {
    return JSON.parse(result.stdout);
  } catch (error) {
    throw new Error(`host helper returned invalid JSON: ${error.message}`);
  }
}

function fixturePath(name) {
  return path.join(fixtureRoot, 'isolated-home', name);
}

function liveKeys() {
  return [...liveByKey.entries()].filter(([, live]) => live).map(([key]) => key).sort();
}

function nativeSnapshot(pid) {
  return callHost('native', pid);
}

function assertNativeSet(snapshot, expectedKeys) {
  const windows = snapshot.nativeWindows ?? [];
  const ids = windows.map((window) => Number(window.windowId));
  if (windows.length !== expectedKeys.length) {
    throw new Error(`CGWindowList reports ${windows.length} spawned-app windows, expected ${expectedKeys.length}`);
  }
  if (ids.some((id) => !Number.isInteger(id) || id <= 0) || new Set(ids).size !== ids.length) {
    throw new Error(`CGWindowList has missing, zero, or duplicate IDs: ${JSON.stringify(ids)}`);
  }
  const actualKeys = ids.map((id) => nativeKeyById.get(id));
  if (actualKeys.some((key) => !key)) {
    throw new Error(`native CGWindowIDs have no Rune creation records: ${JSON.stringify(ids)}`);
  }
  if (JSON.stringify([...actualKeys].sort()) !== JSON.stringify([...expectedKeys].sort())) {
    throw new Error(`native window keys are ${JSON.stringify([...actualKeys].sort())}, expected ${JSON.stringify([...expectedKeys].sort())}`);
  }
  return windows.map((window) => ({
    windowId: Number(window.windowId),
    windowKey: nativeKeyById.get(Number(window.windowId)),
    title: window.title,
    bounds: window.bounds,
  }));
}

async function waitUntil(predicate, description, timeoutMs = 12_000, allowExited = false) {
  const deadline = Date.now() + timeoutMs;
  let lastError = null;
  while (Date.now() < deadline) {
    try {
      const value = predicate();
      if (value) return value;
    } catch (error) {
      lastError = error.message;
    }
    // Process close and buffered stderr delivery can occur in the same event-loop turn.
    // Check already-parsed events first so a successful final ack is not lost to that race.
    if (childExit && !allowExited) throw new Error(`app exited before ${description}: ${JSON.stringify(childExit)}`);
    await delay(80);
  }
  throw new Error(`timed out waiting for ${description}${lastError ? `: ${lastError}` : ''}`);
}

async function waitNative(pid, expectedKeys, timeoutMs = 12_000, allowExited = false) {
  let latest = null;
  let lastAssertion = null;
  try {
    await waitUntil(() => {
      latest = nativeSnapshot(pid);
      try {
        assertNativeSet(latest, expectedKeys);
        lastAssertion = null;
        return true;
      } catch (error) {
        lastAssertion = error.message;
        return false;
      }
    }, `native window set ${JSON.stringify(expectedKeys)}`, timeoutMs, allowExited);
  } catch (error) {
    const summarize = (window) => ({
      windowId: Number(window.windowId),
      windowKey: nativeKeyById.get(Number(window.windowId)) ?? null,
      title: window.title,
      onScreen: window.onScreen ?? null,
      layer: window.layer ?? null,
      bounds: window.bounds,
      ownerPid: window.ownerPid ?? null,
    });
    const observed = (latest?.nativeWindows ?? []).map(summarize);
    const allOwned = (latest?.allOwnedWindows ?? []).map(summarize);
    throw new Error(`${error.message}; lastCGWindowSnapshot=${JSON.stringify({ processDetails: latest?.processDetails ?? null, windows: observed, allOwnedWindows: allOwned })}; lastAssertion=${lastAssertion ?? 'none'}`);
  }
  return latest;
}

function assertNativeSurvivors(snapshot, expectedKeys) {
  const rows = snapshot.nativeWindows ?? [];
  const rowsWithKeys = rows.map((window) => ({
    window,
    key: nativeKeyById.get(Number(window.windowId)) ?? null,
  }));
  const unknown = rowsWithKeys.filter(({ key }) => !key);
  const actualKeys = rowsWithKeys.map(({ key }) => key);
  const missing = expectedKeys.filter((key) => !actualKeys.includes(key));
  const unexpectedLive = actualKeys.filter((key) => !expectedKeys.includes(key) && liveByKey.get(key) !== false);
  if (unknown.length || missing.length || unexpectedLive.length) {
    throw new Error(`native survivor set is invalid: unknown=${JSON.stringify(unknown.map(({ window }) => window.windowId))}, missing=${JSON.stringify(missing)}, unexpectedLive=${JSON.stringify(unexpectedLive)}`);
  }
  return rowsWithKeys.map(({ window, key }) => ({
    windowId: Number(window.windowId),
    windowKey: key,
    title: window.title,
    bounds: window.bounds,
  }));
}

async function waitNativeSurvivors(pid, expectedKeys, description, timeoutMs = 2_000) {
  if (nativeCloseGateStatus !== 'unavailable') return waitNative(pid, expectedKeys, timeoutMs);
  const snapshot = nativeSnapshot(pid);
  const windows = assertNativeSurvivors(snapshot, expectedKeys);
  record('native-window-set-partial', {
    description,
    expectedLiveKeys: expectedKeys,
    observedKeys: windows.map((window) => window.windowKey),
    staleClosedKeys: windows.map((window) => window.windowKey).filter((key) => liveByKey.get(key) === false),
    closeGateReason: nativeCloseGateReason,
  });
  return snapshot;
}

async function waitNativeFrontmost(pid, key, timeoutMs = 5_000) {
  let latest = null;
  try {
    await waitUntil(() => {
      latest = nativeSnapshot(pid);
      const windows = assertNativeSet(latest, liveKeys());
      return windows[0]?.windowKey === key;
    }, `CGWindow order to put ${key} first`, timeoutMs);
  } catch (error) {
    const summarize = (window) => ({
      windowId: Number(window.windowId),
      windowKey: nativeKeyById.get(Number(window.windowId)) ?? null,
      layer: window.layer ?? null,
      onScreen: window.onScreen ?? null,
      title: window.title,
      bounds: window.bounds,
    });
    throw new Error(`${error.message}; lastWindowServerSnapshot=${JSON.stringify({ processDetails: latest?.processDetails ?? null, onScreenLayerZero: (latest?.nativeWindows ?? []).map(summarize), allOwnedWindows: (latest?.allOwnedWindows ?? []).map(summarize) })}`);
  }
  return latest;
}

async function assertNativeStable(pid, expectedKeys, durationMs = 700) {
  const deadline = Date.now() + durationMs;
  let latest;
  while (Date.now() < deadline) {
    latest = nativeSnapshot(pid);
    assertNativeSet(latest, expectedKeys);
    await delay(100);
  }
  return latest;
}

async function waitFixtureEvent(predicate, description, timeoutMs = 12_000, allowExited = false) {
  return waitUntil(() => fixtureEvents.find(predicate), description, timeoutMs, allowExited);
}

async function command(op, windowKey, fields = {}, options = {}) {
  if (!fixtureModeConfirmed) throw new Error('fixture mode is not confirmed; refusing to write control.jsonl');
  const id = `fixture-${++commandSequence}`;
  const item = { id, op, window_key: windowKey, ...fields };
  fs.appendFileSync(path.join(fixtureRoot, 'control.jsonl'), `${JSON.stringify(item)}\n`);
  const ack = await waitFixtureEvent(
    (event) => event.event === 'ack' && event.id === id,
    `${op} acknowledgement ${id}`,
    12_000,
    options.allowAppExit === true,
  );
  if (ack.status === 'error') throw new Error(`${op} ${windowKey} failed: ${ack.error ?? 'fixture returned error'}`);
  record(`fixture-${op}`, {
    id,
    windowKey,
    status: ack.status,
    handled: ack.handled ?? null,
    path: ack.path ?? null,
    native: ack.native ?? null,
    bookmarks: ack.settings?.bookmarks ?? null,
    hiddenQuickAccessItems: ack.home_settings?.hiddenQuickAccessItems ?? null,
  });
  return ack;
}

function assertArray(actual, expected, description) {
  if (!Array.isArray(actual) || JSON.stringify(actual) !== JSON.stringify(expected)) {
    throw new Error(`${description} is ${JSON.stringify(actual)}, expected ${JSON.stringify(expected)}`);
  }
}

function profileJson(relativePath) {
  return JSON.parse(fs.readFileSync(path.join(fixtureRoot, 'profile', relativePath), 'utf8'));
}

function assertPreferenceSnapshot(snapshot, expected, description) {
  if (expected.bookmarks) {
    assertArray(snapshot.settings?.bookmarks, expected.bookmarks, `${description} bookmarks`);
  }
  if (expected.hiddenQuickAccessItems) {
    assertArray(snapshot.home_settings?.hiddenQuickAccessItems, expected.hiddenQuickAccessItems, `${description} hiddenQuickAccessItems`);
  }
}

async function focusWindow(pid, key) {
  const start = fixtureEvents.length;
  const before = nativeSnapshot(pid);
  const beforeWindows = assertNativeSet(before, liveKeys());
  const ack = await command('focus', key);
  if (ack.status !== 'accepted') throw new Error(`focus ${key} was ${ack.status}`);
  const native = appActivationGate.status === 'passed'
    ? await waitNativeFrontmost(pid, key)
    : await waitNative(pid, liveKeys());
  const nativeWindows = assertNativeSet(native, liveKeys());
  if (appActivationGate.status === 'passed') {
    await waitUntil(
      () => fixtureEvents.slice(start).find((event) => event.event === 'focus' && event.window_key === key && event.focused === true),
      `Rune on_window_focus(true) for ${key}`,
      5_000,
    );
  }
  const focusSignals = fixtureEvents.slice(start)
    .filter((event) => event.event === 'focus' && event.window_key === key)
    .map((event) => ({ focused: event.focused, native: event.native }));
  const callbackConfirmed = focusSignals.some((signal) => signal.focused === true);
  if (appActivationGate.status === 'passed') {
    if (!callbackConfirmed || nativeWindows[0]?.windowKey !== key) {
      throw new Error(`active-app focus request for ${key} lacked Rune callback/native ordering evidence`);
    }
    nativeFocusGateStatus = 'passed';
  } else {
    nativeFocusGateStatus = 'unavailable';
    nativeFocusGateReason = appActivationGate.reason ?? 'target application was not active during focus requests';
  }
  record('native-frontmost-window', {
    windowKey: key,
    requestedNativeId: nativeKeyById.has(Number(ack.native)) ? Number(ack.native) : null,
    beforeOrder: beforeWindows.map((window) => window.windowKey),
    afterOrder: nativeWindows.map((window) => window.windowKey),
    requestedWindowFirstAmongFixtureWindows: nativeWindows[0]?.windowKey === key,
    processDetails: native.processDetails ?? null,
    runeWindowFocusSignals: focusSignals,
    runeFocusCallback: callbackConfirmed ? 'true' :
      focusSignals.some((signal) => signal.focused === false) ? 'false' : 'not-observed',
    runeAckFocused: ack.focused ?? null,
  });
}

function nextWindowKey() {
  const numbers = [...nativeKeyById.values()]
    .map((key) => /^iyeris-window-(\d+)$/.exec(key))
    .filter(Boolean)
    .map((match) => Number(match[1]));
  return `iyeris-window-${Math.max(0, ...numbers) + 1}`;
}

async function openWithShortcut(pid, sourceKey, expectedPath, method, expectedPreferences = null) {
  const expectedKey = nextWindowKey();
  const before = liveKeys();
  const ack = await command('key', sourceKey, {
    key: 'o',
    mods: { meta: true, shift: true },
  });
  if (ack.status !== 'accepted') throw new Error(`remapped Meta+Shift+O on ${sourceKey} was ${ack.status}`);
  const created = await waitFixtureEvent(
    (event) => event.event === 'created' && event.window_key === expectedKey && event.live === true,
    `${method} creation of ${expectedKey}`
  );
  if (!Number.isInteger(Number(created.native)) || Number(created.native) <= 0) {
    throw new Error(`${expectedKey} creation lacks a real Rune window number`);
  }
  const expectedKeys = [...before, expectedKey].sort();
  const native = await waitNative(pid, expectedKeys);
  const state = await waitFixtureEvent(
    (event) => event.event === 'state' && event.window_key === expectedKey && event.live === true,
    `${expectedKey} initial state`
  );
  if (path.resolve(state.path) !== path.resolve(expectedPath)) {
    throw new Error(`${expectedKey} opened at ${state.path}, expected inherited path ${expectedPath}`);
  }
  if (expectedPreferences) assertPreferenceSnapshot(state, expectedPreferences, `${expectedKey} initial state`);
  record(method, {
    sourceWindow: sourceKey,
    createdWindow: expectedKey,
    inheritedPath: state.path,
    nativeId: Number(created.native),
    windows: assertNativeSet(native, expectedKeys),
    bookmarks: state.settings?.bookmarks ?? null,
    hiddenQuickAccessItems: state.home_settings?.hiddenQuickAccessItems ?? null,
  });
  return expectedKey;
}

async function openWithPalette(pid, sourceKey, expectedPath, method = 'new-window-palette', expectedPreferences = null) {
  const expectedKey = nextWindowKey();
  const before = liveKeys();
  let ack = await command('key', sourceKey, { key: 'k', mods: { meta: true } });
  if (ack.status !== 'accepted') throw new Error(`Meta+K did not open the command palette on ${sourceKey}`);
  ack = await command('text', sourceKey, { field: 'command-palette-search', text: 'New Window' });
  if (ack.status !== 'accepted') throw new Error('command palette did not accept the New Window query');
  ack = await command('key', sourceKey, { key: 'Enter', mods: {} });
  if (ack.status !== 'accepted') throw new Error('command palette did not accept Enter');
  const created = await waitFixtureEvent(
    (event) => event.event === 'created' && event.window_key === expectedKey && event.live === true,
    `${method} creation of ${expectedKey}`
  );
  const expectedKeys = [...before, expectedKey].sort();
  const native = await waitNative(pid, expectedKeys);
  const state = await waitFixtureEvent(
    (event) => event.event === 'state' && event.window_key === expectedKey && event.live === true,
    `${expectedKey} initial palette state`
  );
  if (path.resolve(state.path) !== path.resolve(expectedPath)) {
    throw new Error(`palette child opened at ${state.path}, expected inherited path ${expectedPath}`);
  }
  if (expectedPreferences) assertPreferenceSnapshot(state, expectedPreferences, `${expectedKey} initial palette state`);
  record(method, {
    sourceWindow: sourceKey,
    createdWindow: expectedKey,
    query: 'New Window',
    inheritedPath: state.path,
    nativeId: Number(created.native),
    windows: assertNativeSet(native, expectedKeys),
    bookmarks: state.settings?.bookmarks ?? null,
    hiddenQuickAccessItems: state.home_settings?.hiddenQuickAccessItems ?? null,
  });
  return expectedKey;
}

async function navigate(pid, key, destination) {
  const ack = await command('navigate', key, { path: destination });
  if (ack.status !== 'accepted') throw new Error(`${key} navigation was ${ack.status}`);
  if (path.resolve(ack.path) !== path.resolve(destination)) {
    throw new Error(`${key} navigate acknowledgement reports ${ack.path}, expected ${destination}`);
  }
  lastPathByKey.set(key, ack.path);
  const native = await waitNativeSurvivors(pid, liveKeys(), `navigation in ${key}`);
  const nativeWindows = nativeCloseGateStatus === 'unavailable'
    ? assertNativeSurvivors(native, liveKeys())
    : assertNativeSet(native, liveKeys());
  record('independent-navigation', { windowKey: key, path: ack.path, nativeWindows });
}

async function bookmarkCurrentWhenReady(windowKey) {
  const deadline = Date.now() + 5_000;
  let ack = null;
  while (Date.now() < deadline) {
    ack = await command('bookmark_current', windowKey);
    if (ack.status === 'accepted') return ack;
    if (ack.status !== 'ignored') throw new Error(`bookmark_current on ${windowKey} returned ${ack.status}: ${ack.error ?? ''}`);
    await delay(120);
  }
  throw new Error(`bookmark_current on ${windowKey} did not become available: ${JSON.stringify(ack)}`);
}

async function closeWindow(pid, key) {
  const expectedKeys = liveKeys().filter((liveKey) => liveKey !== key).sort();
  const ack = await command('close', key);
  if (ack.status !== 'accepted') throw new Error(`close ${key} was ${ack.status}`);
  const closed = await waitFixtureEvent(
    (event) => event.event === 'closed' && event.window_key === key && event.live === false,
    `Rune close callback for ${key}`
  );
  if (Number(closed.native) <= 0 || nativeKeyById.get(Number(closed.native)) !== key) {
    throw new Error(`close callback for ${key} lost its native window number`);
  }
  liveByKey.set(key, false);
  let native;
  if (nativeCloseGateStatus === 'unavailable') {
    native = await waitNativeSurvivors(pid, expectedKeys, `close ${key}`);
  } else {
    try {
      native = await waitNative(pid, expectedKeys, appActivationGate.status === 'passed' ? 12_000 : 2_000);
    } catch (error) {
      if (appActivationGate.status === 'passed') throw error;
      nativeCloseGateStatus = 'unavailable';
      nativeCloseGateReason = `native close of ${key} could not be confirmed while the target app was inactive: ${error.message}`;
      native = nativeSnapshot(pid);
      const observed = (native.nativeWindows ?? []).map((window) => ({
        windowId: Number(window.windowId),
        windowKey: nativeKeyById.get(Number(window.windowId)) ?? null,
      }));
      record('native-close-unavailable', {
        closedWindow: key,
        closedNativeId: Number(closed.native),
        expectedRemainingKeys: expectedKeys,
        observedNativeWindows: observed,
        processDetails: native.processDetails ?? null,
        reason: nativeCloseGateReason,
      });
    }
  }
  if (expectedKeys.length > 0 && childExit) throw new Error(`app exited while ${JSON.stringify(expectedKeys)} remained open`);
  const nativeWindows = nativeCloseGateStatus === 'unavailable'
    ? assertNativeSurvivors(native, expectedKeys)
    : assertNativeSet(native, expectedKeys);
  record('close-window', {
    closedWindow: key,
    closedNativeId: Number(closed.native),
    remainingKeys: expectedKeys,
    nativeWindows,
    nativeCloseVerification: nativeCloseGateStatus === 'unavailable' ? 'unavailable' : 'passed',
  });
  return native;
}

function flatten(node, output = []) {
  if (!node || typeof node !== 'object') return output;
  output.push(node);
  for (const childNode of node.children ?? []) flatten(childNode, output);
  return output;
}

function stringsIn(node) {
  return flatten(node).flatMap((entry) => ['title', 'description', 'value', 'identifier', 'help']
    .filter((field) => typeof entry[field] === 'string')
    .map((field) => entry[field]));
}

function assertAxMapping(snapshot, expectedKeys) {
  const rows = snapshot.nativeWindows ?? [];
  const ax = snapshot.accessibilityWindows ?? [];
  if (rows.length !== expectedKeys.length || ax.length !== expectedKeys.length) {
    throw new Error(`AX/native window count mismatch: AX=${ax.length}, native=${rows.length}, expected=${expectedKeys.length}`);
  }
  const axKeys = ax.map((window) => window.windowKey);
  if (new Set(axKeys).size !== axKeys.length || JSON.stringify([...axKeys].sort()) !== JSON.stringify([...expectedKeys].sort())) {
    throw new Error(`AX window keys are ${JSON.stringify(axKeys)}, expected ${JSON.stringify(expectedKeys)}`);
  }
  const nativeIds = rows.map((window) => Number(window.windowId));
  for (const window of ax) {
    const id = [...nativeKeyById.entries()].find(([, key]) => key === window.windowKey)?.[0];
    if (!id || !nativeIds.includes(id)) throw new Error(`AX window ${window.windowKey} does not map to a CGWindowID`);
  }
  return snapshot;
}

async function axSnapshot(pid, expectedKeys = liveKeys()) {
  return assertAxMapping(callHost('snapshot', pid), expectedKeys);
}

async function axFocus(pid, key) {
  callHost('raise', pid, key);
  let lastKey = null;
  const deadline = Date.now() + 3_000;
  while (Date.now() < deadline) {
    const snapshot = await axSnapshot(pid);
    lastKey = snapshot.focusedWindow?.windowKey ?? null;
    if (lastKey === key) return snapshot;
    await delay(80);
  }
  throw new Error(`AX reports ${lastKey ?? 'no focused window'} after raising ${key}`);
}

function postActualKey(pid, key, modifiers = []) {
  callHost('key', pid, key, ...modifiers);
}

function postActualText(pid, text) {
  callHost('text', pid, text);
}

async function actualKeyboardGate(pid, rootKey, rootPath) {
  const initial = await axSnapshot(pid);
  await axFocus(pid, rootKey);
  const beforeDefault = liveKeys();
  postActualKey(pid, 'n', ['command']);
  await delay(700);
  await waitNative(pid, beforeDefault);
  record('ax-default-shortcut-replaced', { chord: 'Meta+N', nativeWindows: assertNativeSet(nativeSnapshot(pid), beforeDefault) });

  await axFocus(pid, rootKey);
  const shortcutChild = await actualOpen(pid, rootKey, `${rootPath}`, 'actual-remapped-keyboard-shortcut');
  await closeWindow(pid, shortcutChild);

  await axFocus(pid, rootKey);
  postActualKey(pid, 'k', ['command']);
  await delay(150);
  postActualText(pid, 'New Window');
  await delay(250);
  const paletteTree = await axSnapshot(pid);
  const rootWindow = paletteTree.accessibilityWindows.find((window) => window.windowKey === rootKey);
  if (!stringsIn(rootWindow).some((value) => value.includes('command-result-new-window') || value.includes('New Window'))) {
    throw new Error('AX did not expose the New Window palette choice after the real keyboard query');
  }
  const expectedKey = nextWindowKey();
  postActualKey(pid, 'return');
  const paletteChild = await waitForCreatedAndNative(pid, expectedKey, [...liveKeys(), expectedKey].sort());
  const paletteState = await waitFixtureEvent(
    (event) => event.event === 'state' && event.window_key === expectedKey && event.live === true,
    `actual palette child state ${expectedKey}`
  );
  if (path.resolve(paletteState.path) !== path.resolve(rootPath)) {
    throw new Error(`actual palette child opened at ${paletteState.path}, expected ${rootPath}`);
  }
  record('actual-keyboard-palette', { query: 'New Window', createdWindow: expectedKey, nativeId: paletteChild.nativeId });
  await closeWindow(pid, expectedKey);
  await axSnapshot(pid);
  record('ax-keyboard-focus-gate', { status: 'passed', initialWindows: initial.accessibilityWindows.length });
}

async function actualOpen(pid, sourceKey, expectedPath, method) {
  const expectedKey = nextWindowKey();
  const before = liveKeys();
  postActualKey(pid, 'o', ['command', 'shift']);
  const result = await waitForCreatedAndNative(pid, expectedKey, [...before, expectedKey].sort());
  const state = await waitFixtureEvent(
    (event) => event.event === 'state' && event.window_key === expectedKey && event.live === true,
    `${method} state`
  );
  if (path.resolve(state.path) !== path.resolve(expectedPath)) {
    throw new Error(`${method} opened at ${state.path}, expected ${expectedPath}`);
  }
  record(method, { sourceWindow: sourceKey, createdWindow: expectedKey, inheritedPath: state.path, nativeId: result.nativeId });
  return expectedKey;
}

async function waitForCreatedAndNative(pid, key, expectedKeys) {
  const created = await waitFixtureEvent(
    (event) => event.event === 'created' && event.window_key === key && event.live === true,
    `native creation event for ${key}`
  );
  const native = await waitNative(pid, expectedKeys);
  return { nativeId: Number(created.native), windows: assertNativeSet(native, expectedKeys) };
}

async function runNativeLifecycle(appPath) {
  const spec = JSON.parse(fs.readFileSync(specPath, 'utf8'));
  prepareFixture();
  const trust = callHost('trust');
  if (trust.accessibilityTrusted === true) {
    axKeyboardFocusGate = { status: 'pending', signal: 'AXIsProcessTrusted=true', reason: null };
  } else {
    axKeyboardFocusGate = { status: 'unavailable', signal: 'AXIsProcessTrusted=false', reason: 'macOS Accessibility permission is unavailable for this runner' };
  }
  startApp(appPath);
  await waitUntil(() => fixtureModeConfirmed, 'isolated native fixture root confirmation');
  const rootCreated = await waitFixtureEvent((event) => event.event === 'created' && event.window_key === 'main' && event.live === true, 'root Rune window creation');
  if (!Number.isInteger(Number(rootCreated.native)) || Number(rootCreated.native) <= 0) throw new Error('root Rune window has no native CGWindowID');
  const rootPath = fixturePath('A');
  const initialState = await waitFixtureEvent((event) => event.event === 'state' && event.window_key === 'main' && event.live === true, 'root window state');
  if (path.resolve(initialState.path) !== path.resolve(rootPath)) throw new Error(`root opened at ${initialState.path}, expected ${rootPath}`);
  const initialNative = await waitNative(child.pid, ['main']);
  nativeLifecycleStatus = 'in-progress';
  record('one-native-root', { rootWindow: 'main', path: rootPath, nativeId: Number(rootCreated.native), nativeWindows: assertNativeSet(initialNative, ['main']) });

  if (Object.hasOwn(process.env, 'RUNE_OPEN_INACTIVE')) {
    appActivationGate = {
      status: 'unavailable',
      activationReturned: null,
      processDetails: nativeSnapshot(child.pid).processDetails ?? null,
      reason: 'RUNE_OPEN_INACTIVE is set in the runner environment; preserving that launch policy',
    };
  } else {
    const activation = callHost('activate', child.pid);
    let activationObservation = activation.processDetails ?? null;
    if (activation.activationReturned) {
      const activationDeadline = Date.now() + 5_000;
      while (Date.now() < activationDeadline) {
        const native = nativeSnapshot(child.pid);
        activationObservation = native.processDetails ?? null;
        if (
          activationObservation?.processActive === true &&
          Number(activationObservation.frontmostApplication?.pid) === child.pid
        ) break;
        await delay(100);
      }
    }
    const active = activationObservation?.processActive === true &&
      Number(activationObservation.frontmostApplication?.pid) === child.pid;
    appActivationGate = {
      status: active ? 'passed' : 'unavailable',
      activationReturned: activation.activationReturned,
      processDetails: activationObservation,
      reason: active ? null : 'target app did not become the active frontmost macOS application',
    };
    record('target-app-activation', {
      activationReturned: activation.activationReturned,
      processDetails: activationObservation,
      status: appActivationGate.status,
    });
  }

  let ack = await command('key', 'main', { key: 'n', mods: { meta: true } });
  if (ack.status !== 'ignored') throw new Error(`default Meta+N should be ignored after remapping, received ${ack.status}`);
  await assertNativeStable(child.pid, ['main']);
  record('default-shortcut-replaced', { chord: 'Meta+N', nativeWindowCount: 1 });

  const firstChild = await openWithShortcut(child.pid, 'main', rootPath, 'remapped-new-window');
  await navigate(child.pid, firstChild, fixturePath('B'));
  if (path.resolve(lastPathByKey.get('main')) !== path.resolve(rootPath)) throw new Error('navigating the child changed the root path');
  record('independent-child-navigation', { rootPath: lastPathByKey.get('main'), childPath: lastPathByKey.get(firstChild) });

  const bookmarkA = fixturePath('A');
  const bookmarkB = fixturePath('B');
  const bookmarksAB = [bookmarkA, bookmarkB];
  const hiddenHomeItems = ['desktop', 'documents'];

  let preferenceAck = await bookmarkCurrentWhenReady('main');
  assertPreferenceSnapshot(preferenceAck, { bookmarks: [bookmarkA] }, 'root bookmark action acknowledgement');
  assertArray(profileJson('settings.v4.json').bookmarks, [bookmarkA], 'profile bookmarks after root edit');
  record('root-bookmark-edit', { windowKey: 'main', currentPath: preferenceAck.path, bookmarks: profileJson('settings.v4.json').bookmarks });

  preferenceAck = await command('home_quick_access_visible', 'main', { item_id: 'desktop', visible: false });
  assertPreferenceSnapshot(preferenceAck, { hiddenQuickAccessItems: ['desktop'] }, 'root Home list action acknowledgement');
  assertArray(profileJson('home-settings.v4.json').hiddenQuickAccessItems, ['desktop'], 'profile Home list after root edit');
  record('root-home-list-edit', { windowKey: 'main', hiddenQuickAccessItems: profileJson('home-settings.v4.json').hiddenQuickAccessItems });

  preferenceAck = await bookmarkCurrentWhenReady(firstChild);
  assertPreferenceSnapshot(preferenceAck, { bookmarks: bookmarksAB }, 'stale child bookmark merge acknowledgement');
  assertArray(profileJson('settings.v4.json').bookmarks, bookmarksAB, 'profile bookmarks after stale child edit');
  record('stale-child-bookmark-edit', { windowKey: firstChild, currentPath: preferenceAck.path, bookmarks: profileJson('settings.v4.json').bookmarks });

  preferenceAck = await command('home_quick_access_visible', firstChild, { item_id: 'documents', visible: false });
  assertPreferenceSnapshot(preferenceAck, { hiddenQuickAccessItems: hiddenHomeItems }, 'stale child Home list merge acknowledgement');
  assertArray(profileJson('home-settings.v4.json').hiddenQuickAccessItems, hiddenHomeItems, 'profile Home list after stale child edit');
  record('stale-child-home-list-edit', { windowKey: firstChild, hiddenQuickAccessItems: profileJson('home-settings.v4.json').hiddenQuickAccessItems });
  if (path.resolve(lastPathByKey.get('main')) !== path.resolve(rootPath) ||
      path.resolve(lastPathByKey.get(firstChild)) !== path.resolve(fixturePath('B'))) {
    throw new Error('shared preference edits changed a window path before opening the grandchild');
  }

  await focusWindow(child.pid, 'main');
  await focusWindow(child.pid, firstChild);
  const expectedPreferences = { bookmarks: bookmarksAB, hiddenQuickAccessItems: hiddenHomeItems };
  const grandchild = await openWithShortcut(child.pid, firstChild, fixturePath('B'), 'child-of-child', expectedPreferences);
  const paletteChild = await openWithPalette(child.pid, grandchild, fixturePath('B'), 'new-window-palette', expectedPreferences);
  const navigationAfterChildren = Object.fromEntries(liveKeys().map((key) => [key, lastPathByKey.get(key)]));
  const expectedNavigationAfterChildren = {
    main: fixturePath('A'),
    [firstChild]: fixturePath('B'),
    [grandchild]: fixturePath('B'),
    [paletteChild]: fixturePath('B'),
  };
  for (const [key, expectedPath] of Object.entries(expectedNavigationAfterChildren)) {
    if (path.resolve(navigationAfterChildren[key]) !== path.resolve(expectedPath)) {
      throw new Error(`${key} lost its independent navigation after child/grandchild creation: ${navigationAfterChildren[key]}`);
    }
  }
  record('per-window-live-navigation', { paths: navigationAfterChildren });

  await closeWindow(child.pid, firstChild);
  if (path.resolve(lastPathByKey.get('main')) !== path.resolve(rootPath)) throw new Error('closing the first child changed root navigation state');
  await navigate(child.pid, 'main', fixturePath('C'));
  if (path.resolve(lastPathByKey.get(grandchild)) !== path.resolve(fixturePath('B')) ||
      path.resolve(lastPathByKey.get(paletteChild)) !== path.resolve(fixturePath('B'))) {
    throw new Error('navigating the root changed a surviving child path');
  }

  await closeWindow(child.pid, 'main');
  await navigate(child.pid, grandchild, fixturePath('C'));
  if (path.resolve(lastPathByKey.get(paletteChild)) !== path.resolve(fixturePath('B'))) {
    throw new Error('navigating a surviving grandchild changed its sibling');
  }
  await closeWindow(child.pid, paletteChild);
  if (liveKeys().length !== 1 || liveKeys()[0] !== grandchild) throw new Error('closing from either side did not leave the expected final survivor');

  if (axKeyboardFocusGate.status === 'pending') {
    try {
      await actualKeyboardGate(child.pid, grandchild, fixturePath('C'));
      axKeyboardFocusGate = { status: 'passed', signal: 'AXIsProcessTrusted=true', reason: null };
    } catch (error) {
      axKeyboardFocusGate = { status: 'failed', signal: 'AXIsProcessTrusted=true', reason: error.message };
      record('ax-keyboard-focus-gate-failed', { error: error.message });
      for (const extraKey of liveKeys().filter((key) => key !== grandchild)) {
        await closeWindow(child.pid, extraKey);
      }
    }
  }

  const exitPromise = new Promise((resolve) => {
    if (childExit) resolve(childExit);
    else child.once('close', (code, signal) => resolve({ code, signal }));
  });
  const finalAck = await command('close', grandchild, {}, { allowAppExit: true });
  if (finalAck.status !== 'accepted') throw new Error(`last close was ${finalAck.status}`);
  const closed = await waitFixtureEvent(
    (event) => event.event === 'closed' && event.window_key === grandchild && event.live === false,
    'last Rune window close callback',
    12_000,
    true,
  );
  liveByKey.set(grandchild, false);
  const exit = await Promise.race([exitPromise, delay(8_000).then(() => null)]);
  if (!exit) throw new Error('app process remained alive after closing its last native window');
  const noWindows = await waitNative(child.pid, [], 8_000, true);
  if (exit.code !== 0) throw new Error(`app exited with ${exit.code ?? exit.signal} after last close`);
  record('close-last', { closedNativeId: Number(closed.native), processExit: exit, nativeWindows: assertNativeSet(noWindows, []) });
  checkSettingsPreserved();
  if (nativeCloseGateStatus === 'pending') nativeCloseGateStatus = 'passed';
  nativeLifecycleStatus = nativeCloseGateStatus === 'passed' ? 'passed' : 'partial';
  if (nativeLifecycleStatus === 'partial') {
    record('native-lifecycle-partial', { nativeCloseGateStatus, reason: nativeCloseGateReason });
  }
  return { spec, exit };
}

function checkSettingsPreserved() {
  const settingsPath = path.join(fixtureRoot, 'profile', 'settings.v4.json');
  settingsAfter = JSON.parse(fs.readFileSync(settingsPath, 'utf8'));
  for (const [key, expected] of Object.entries({ viewMode: 'grid', showHiddenFiles: true })) {
    if (settingsAfter[key] !== expected) throw new Error(`settings.${key} is ${JSON.stringify(settingsAfter[key])}, expected ${JSON.stringify(expected)}`);
  }
  const expectedBookmarks = [fixturePath('A'), fixturePath('B')];
  assertArray(settingsAfter.bookmarks, expectedBookmarks, 'saved shared bookmarks');
  const shortcut = settingsAfter.shortcuts?.['new-window'];
  if (JSON.stringify(shortcut) !== JSON.stringify(['Meta', 'Shift', 'O'])) {
    throw new Error(`new-window shortcut changed to ${JSON.stringify(shortcut)}`);
  }
  const homeSettings = profileJson('home-settings.v4.json');
  if (homeSettings.schemaVersion !== 1) throw new Error('Home settings fixture no longer has schemaVersion 1');
  assertArray(homeSettings.hiddenQuickAccessItems, ['desktop', 'documents'], 'saved shared Home settings');
  record('settings-preserved', {
    viewMode: settingsAfter.viewMode,
    showHiddenFiles: settingsAfter.showHiddenFiles,
    newWindowShortcut: shortcut,
    bookmarks: settingsAfter.bookmarks,
    hiddenQuickAccessItems: homeSettings.hiddenQuickAccessItems,
    homeSettingsSchemaVersion: homeSettings.schemaVersion,
  });
}

function writeArtifact(outcome, error = null) {
  const artifact = {
    schemaVersion: 1,
    suite: 'iyeris-native-new-window-macos',
    completedAt: new Date().toISOString(),
    iyerisGitHead,
    runeRevision,
    sourceHashes,
    platform: { platform: process.platform, release: os.release(), arch: process.arch },
    launchContext: {
      runeOpenInactivePresent: Object.hasOwn(process.env, 'RUNE_OPEN_INACTIVE'),
      runeOpenInactiveValue: process.env.RUNE_OPEN_INACTIVE ?? null,
    },
    appBinary: appBinaryPath ? path.relative(repositoryRoot, appBinaryPath) : null,
    appBinarySha256: appBinaryPath && fs.existsSync(appBinaryPath) ? hashFile(appBinaryPath) : null,
    fixtureSupportProbe: supportProbe ? { exitCode: supportProbe.status, stdout: supportProbe.stdout.trim(), stderr: supportProbe.stderr.trim() } : null,
    appPid: child?.pid ?? null,
    fixtureRoot,
    fixtureModeConfirmed,
    nativeLifecycleStatus,
    nativeFocusGate: { status: nativeFocusGateStatus, reason: nativeFocusGateReason },
    nativeCloseGate: { status: nativeCloseGateStatus, reason: nativeCloseGateReason },
    appActivationGate,
    axKeyboardFocusGate,
    specification: 'crates/iyeris-app/scripts/native-window-fixture.json',
    result: outcome,
    failure: error ? String(error) : (failures.length ? failures.join('\n') : null),
    baseline: events.find((event) => event.id === 'one-native-root') ?? null,
    settingsBefore,
    settingsAfter,
    nativeWindowCreationRecords: [...nativeKeyById.entries()].map(([windowId, windowKey]) => ({ windowId, windowKey })),
    fixtureEvents,
    events,
    controlFile: fixtureRoot ? path.join(fixtureRoot, 'control.jsonl') : null,
    output: {
      stdoutSha256: createHash('sha256').update(stdout).digest('hex'),
      stderrSha256: createHash('sha256').update(stderr).digest('hex'),
      stdoutTail: stdout.slice(-8000),
      stderrTail: stderr.slice(-8000),
      processExit: childExit,
    },
    retainedEvidence: true,
  };
  fs.mkdirSync(path.dirname(artifactPath), { recursive: true });
  fs.writeFileSync(artifactPath, `${JSON.stringify(artifact, null, 2)}\n`);
  return artifact;
}

async function main() {
  let result = 'failed';
  let failure = null;
  try {
    const appPath = buildInputs();
    await runNativeLifecycle(appPath);
    if (appActivationGate.status === 'failed' || axKeyboardFocusGate.status === 'failed' || nativeFocusGateStatus === 'failed') {
      result = 'failed';
      failure = [appActivationGate.reason, axKeyboardFocusGate.reason, nativeFocusGateReason].filter(Boolean).join('; ') || 'native focus/input gate failed';
    } else if (
      nativeLifecycleStatus === 'passed' &&
      nativeFocusGateStatus === 'passed' &&
      nativeCloseGateStatus === 'passed' &&
      appActivationGate.status === 'passed' &&
      axKeyboardFocusGate.status === 'passed'
    ) {
      result = 'passed';
    } else if (nativeLifecycleStatus === 'passed' || nativeLifecycleStatus === 'partial') {
      result = 'partial';
      failure = `native lifecycle=${nativeLifecycleStatus}; native focus=${nativeFocusGateStatus}; native close=${nativeCloseGateStatus}; app activation=${appActivationGate.status}; AX keyboard/focus=${axKeyboardFocusGate.status}`;
    } else {
      result = 'failed';
      failure = [appActivationGate.reason, axKeyboardFocusGate.reason].filter(Boolean).join('; ') || 'native E2E failed';
    }
  } catch (error) {
    failure = error?.stack ?? String(error);
    failures.push(failure);
    if (child && !childExit) {
      child.kill('SIGTERM');
      await Promise.race([new Promise((resolve) => child.once('close', resolve)), delay(3_000)]);
    }
  }
  const artifact = writeArtifact(result, failure);
  if (result === 'passed') {
    console.log(`Native New Window E2E passed; artifact at ${artifactPath}`);
    console.log(`Fixture retained at ${fixtureRoot}`);
    return 0;
  }
  if (result === 'partial') {
    console.error(`Native fixture result is partial: lifecycle=${nativeLifecycleStatus}, focus=${nativeFocusGateStatus}, close=${nativeCloseGateStatus}, activation=${appActivationGate.status}, AX keyboard/focus=${axKeyboardFocusGate.status} (${axKeyboardFocusGate.signal}).`);
  } else {
    console.error(`Native New Window E2E failed: ${failure?.split('\n')[0] ?? 'unknown failure'}`);
  }
  console.error(`Artifact retained at ${artifactPath}`);
  if (fixtureRoot) console.error(`Fixture retained at ${fixtureRoot}`);
  if (artifact.nativeLifecycleStatus === 'passed') return 1;
  return 1;
}

process.exitCode = await main();
