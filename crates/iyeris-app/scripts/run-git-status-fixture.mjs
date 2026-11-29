import { spawn, spawnSync } from 'node:child_process';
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
  mutationJson,
  ...fixtureFlags
] = process.argv.slice(2);
const maxOutputBytes = 8 * 1024 * 1024;
const timeoutMs = 60_000;

function fail(message) {
  throw new Error(message);
}

function assertBelow(root, candidate, label) {
  const relative = path.relative(root, candidate);
  if (relative === '..' || relative.startsWith(`..${path.sep}`) || path.isAbsolute(relative)) {
    fail(`${label} must remain below its allocated fixture root`);
  }
}

function isolatedGitEnvironment(fixtureRoot) {
  const env = Object.fromEntries(
    Object.entries(process.env).filter(([key]) => !key.toUpperCase().startsWith('GIT_'))
  );
  Object.assign(env, {
    GIT_CONFIG_NOSYSTEM: '1',
    GIT_CONFIG_GLOBAL: path.join(fixtureRoot, 'git-global-config'),
    GIT_CEILING_DIRECTORIES: fs.realpathSync(fixtureRoot),
    GIT_TERMINAL_PROMPT: '0',
  });
  return env;
}

function runGit(args, cwd, env) {
  const result = spawnSync('git', args, {
    cwd,
    env,
    encoding: 'buffer',
    shell: false,
    windowsHide: true,
    stdio: 'pipe',
    maxBuffer: maxOutputBytes,
  });
  if (result.error || result.status !== 0) {
    fail(
      `Git fixture verification failed (${args.join(' ')}): ${result.error?.message ?? result.status}; ${result.stderr?.toString('utf8').trim() ?? ''}`
    );
  }
  return result.stdout ?? Buffer.alloc(0);
}

function parsePorcelain(bytes) {
  return bytes
    .toString('utf8')
    .split('\0')
    .filter(Boolean)
    .map((record) => ({ xy: record.slice(0, 2), path: record.slice(3) }));
}

function sha256(bytes) {
  return createHash('sha256').update(bytes).digest('hex');
}

async function run() {
  if (
    !appArgument ||
    !fixtureRootArgument ||
    !treeArgument ||
    !scriptArgument ||
    !evidenceArgument ||
    !mutationJson
  ) {
    fail(
      'Expected app, fixture root, output tree, action script, evidence path, and mutation configuration'
    );
  }
  const appPath = path.resolve(appArgument);
  const fixtureRoot = path.resolve(fixtureRootArgument);
  const treePath = path.resolve(treeArgument);
  const scriptPath = path.resolve(scriptArgument);
  const evidencePath = path.resolve(evidenceArgument);
  const mutation = JSON.parse(mutationJson);
  const manifestPath = path.join(fixtureRoot, 'git-status-fixture.json');
  const manifest = JSON.parse(fs.readFileSync(manifestPath, 'utf8'));
  const rootStats = fs.lstatSync(fixtureRoot);
  if (!rootStats.isDirectory() || rootStats.isSymbolicLink())
    fail('Git fixture root must be a real allocated directory');
  const realRoot = fs.realpathSync(fixtureRoot);
  const repoRoot = path.resolve(fixtureRoot, ...manifest.repoRelativePath.split('/'));
  const realRepo = fs.realpathSync(repoRoot);
  assertBelow(realRoot, realRepo, 'Git repository');
  const repoStats = fs.lstatSync(repoRoot);
  if (!repoStats.isDirectory() || repoStats.isSymbolicLink())
    fail('Git repository root must be a real directory');
  const gitDirectory = path.join(repoRoot, '.git');
  const gitStats = fs.lstatSync(gitDirectory);
  if (!gitStats.isDirectory() || gitStats.isSymbolicLink())
    fail('Fixture .git must be a real directory');
  if (
    !mutation ||
    typeof mutation.path !== 'string' ||
    typeof mutation.before !== 'string' ||
    typeof mutation.after !== 'string'
  ) {
    fail('Git refresh mutation configuration is invalid');
  }
  const target = path.resolve(repoRoot, ...mutation.path.split('/'));
  assertBelow(realRepo, fs.realpathSync(path.dirname(target)), 'Mutation parent');
  if (path.relative(repoRoot, target).split(path.sep)[0] === '.git')
    fail('Git refresh mutation cannot target repository metadata');
  const targetStats = fs.lstatSync(target);
  if (!targetStats.isFile() || targetStats.isSymbolicLink())
    fail('Git refresh target must be a regular fixture file');
  const originalBytes = fs.readFileSync(target);
  if (originalBytes.toString('utf8') !== mutation.before)
    fail('Git refresh target does not contain the expected baseline bytes');
  const env = isolatedGitEnvironment(fixtureRoot);
  const initialStatus = parsePorcelain(
    runGit(['status', '--porcelain=v1', '-z', '--untracked-files=all'], repoRoot, env)
  );
  const initialTargetStatus = initialStatus.find((record) => record.path === mutation.path);
  if (initialTargetStatus)
    fail(
      `Git refresh target was not clean before app launch: ${JSON.stringify(initialTargetStatus)}`
    );
  const headBefore = runGit(['rev-parse', 'HEAD'], repoRoot, env).toString('utf8').trim();
  if (headBefore !== manifest.head) fail('Git refresh fixture HEAD changed before app launch');

  const appArgs = [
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
  ];
  const child = spawn(appPath, appArgs, {
    cwd: workspaceRoot,
    env,
    shell: false,
    windowsHide: true,
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  let stdout = '';
  let stderr = '';
  let mutationCount = 0;
  let mutationAt = null;
  let mutationError = null;
  let timedOut = false;
  const mutationMarker = `rune-mark ${mutation.marker} `;
  const applyMutation = () => {
    mutationCount += 1;
    if (mutationCount > 1) {
      mutationError = new Error('Git refresh mutation marker repeated');
      child.kill('SIGTERM');
      return;
    }
    try {
      const currentBytes = fs.readFileSync(target);
      if (!currentBytes.equals(originalBytes))
        fail('Git refresh target changed before the mutation barrier');
      const replacementBytes = Buffer.from(mutation.after, 'utf8');
      if (currentBytes.equals(replacementBytes))
        fail('Git refresh replacement bytes must differ from baseline');
      fs.writeFileSync(target, replacementBytes);
      if (!fs.readFileSync(target).equals(replacementBytes))
        fail('Git refresh replacement bytes did not persist');
      mutationAt = new Date().toISOString();
    } catch (error) {
      mutationError = error;
      child.kill('SIGTERM');
    }
  };
  const append = (which, chunk) => {
    if (which === 'stdout') stdout += chunk;
    else stderr += chunk;
    const markerCount = stdout.split(mutationMarker).length - 1;
    while (mutationCount < markerCount) applyMutation();
    if (Buffer.byteLength(stdout) + Buffer.byteLength(stderr) > maxOutputBytes) {
      mutationError = new Error('Git refresh app output exceeded the 8 MiB safety bound');
      child.kill('SIGTERM');
    }
  };
  const timeout = setTimeout(() => {
    timedOut = true;
    child.kill('SIGTERM');
  }, timeoutMs);
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  child.stdout.on('data', (chunk) => append('stdout', chunk));
  child.stderr.on('data', (chunk) => append('stderr', chunk));
  child.once('error', (error) => {
    mutationError = new Error(`Could not launch app binary: ${error.message}`);
  });
  const result = await new Promise((resolve) => {
    child.once('close', (code, signal) => resolve({ code, signal }));
  }).finally(() => clearTimeout(timeout));
  process.stdout.write(stdout);
  process.stderr.write(stderr);

  const finalBytes = fs.readFileSync(target);
  const finalStatus = parsePorcelain(
    runGit(['status', '--porcelain=v1', '-z', '--untracked-files=all'], repoRoot, env)
  );
  const headAfter = runGit(['rev-parse', 'HEAD'], repoRoot, env).toString('utf8').trim();
  const evidence = {
    schemaVersion: 1,
    ok:
      !mutationError &&
      !timedOut &&
      result.code === 0 &&
      mutationCount === 1 &&
      finalBytes.toString('utf8') === mutation.after &&
      headAfter === manifest.head &&
      finalStatus.some((record) => record.path === mutation.path && record.xy === ' M'),
    fixtureRoot: '<fixture-root>',
    repository: manifest.repoRelativePath,
    branch: manifest.branch,
    headBefore,
    headAfter,
    mutation: {
      marker: mutation.marker,
      markerCount: mutationCount,
      path: mutation.path,
      beforeSha256: sha256(originalBytes),
      afterSha256: sha256(finalBytes),
      beforeContentsMatch: originalBytes.toString('utf8') === mutation.before,
      afterContentsMatch: finalBytes.toString('utf8') === mutation.after,
      at: mutationAt,
    },
    gitStatusAfter: finalStatus,
    appExit: result,
    timedOut,
    error: mutationError?.message ?? null,
  };
  fs.mkdirSync(path.dirname(evidencePath), { recursive: true });
  fs.writeFileSync(evidencePath, `${JSON.stringify(evidence, null, 2)}\n`);
  if (mutationError) fail(mutationError.message);
  if (timedOut) fail('App did not finish the Git refresh fixture before timeout');
  if (mutationCount !== 1)
    fail(`App emitted ${mutationCount} Git refresh mutation markers, expected one`);
  if (result.code !== 0)
    fail(`App exited with ${result.code ?? result.signal} during Git refresh fixture`);
  if (!evidence.ok)
    fail('Git refresh mutation or repository integrity evidence did not meet expectations');
}

run().catch((error) => {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
});
