import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const workflowPath = path.join(root, '.github', 'workflows', 'v4-native-verification.yml');
const temporaryRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'iyeris-native-evidence-fixtures-'));
const isolatedRepo = path.join(temporaryRoot, 'repo');
const targetRoot = path.join(temporaryRoot, 'target');
const fakeSource = path.join(temporaryRoot, 'fake-app.rs');
const fakeBinary = path.join(
  temporaryRoot,
  process.platform === 'win32' ? 'fake-app.exe' : 'fake-app'
);
const invocationLog = path.join(temporaryRoot, 'invocations.jsonl');

const fakeAppSource = String.raw`
use std::{env, fs::OpenOptions, io::Write, process};

fn main() {
    let arguments = env::args().skip(1).collect::<Vec<_>>();
    let log_path = env::var("IYERIS_FAKE_APP_LOG").expect("fixture log path");
    let mut log = OpenOptions::new().create(true).append(true).open(log_path).unwrap();
    writeln!(log, "{}", serde_json_placeholder(&arguments)).unwrap();
    match env::var("IYERIS_FAKE_APP_MODE").as_deref() {
        Ok("backend-unavailable") => {
            eprintln!("Rune's Metal backend needs a Metal device");
            process::exit(101);
        }
        _ => {
            eprintln!("fixture ordinary application failure");
            process::exit(41);
        }
    }
}

fn serde_json_placeholder(arguments: &[String]) -> String {
    arguments.join(" ").replace('\\', "\\\\").replace('"', "\\\"")
}
`;

function run(command, args, env, cwd = root) {
  return spawnSync(command, args, {
    cwd,
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout: 120_000,
    maxBuffer: 8 * 1024 * 1024,
    env,
  });
}

function runnerArtifactSnapshot() {
  const paths = [
    path.join(root, 'target', 'e2e', 'app-artifact.json'),
    path.join(root, 'target', 'e2e', 'app-browser-sidebar-quick-access--artifact.json'),
  ];
  return paths.map((file) => ({
    path: path.relative(root, file),
    exists: fs.existsSync(file),
    sha256: fs.existsSync(file)
      ? createHash('sha256').update(fs.readFileSync(file)).digest('hex')
      : null,
  }));
}

function copyIsolatedRunnerWorkspace(destination) {
  const excludedDirectories = new Set([
    '.agents',
    '.aws',
    '.codex',
    '.git',
    'coverage',
    'coverage-headless',
    'dist',
    'node_modules',
    'target',
  ]);
  fs.cpSync(root, destination, {
    recursive: true,
    filter: (source) => {
      if (source === root) return true;
      const relative = path.relative(root, source);
      return !relative.split(path.sep).some((segment) => excludedDirectories.has(segment));
    },
  });
}

function scratchArtifactPath(name) {
  const candidates = [
    path.join(targetRoot, 'e2e', name),
    path.join(isolatedRepo, 'target', 'e2e', name),
  ];
  return candidates.find((candidate) => fs.existsSync(candidate)) ?? candidates[0];
}

function workflowProblems(workflow) {
  const problems = [];
  const count = (pattern) => workflow.match(pattern)?.length ?? 0;
  if (count(/node scripts\/check-v3-parity\.mjs --capture-v4-core/g) !== 1) {
    problems.push('workspace E2E must run exactly one v4-core evidence capture');
  }
  if (count(/node scripts\/check-v3-parity\.mjs --capture-v4-headless/g) !== 1) {
    problems.push('headless verification must run exactly one v4-headless evidence capture');
  }
  if (/run:\s*cargo run --locked -p iyeris-e2e/.test(workflow)) {
    problems.push('raw core E2E command bypasses the evidence capture wrapper');
  }
  if (!workflow.includes('run: npm ci')) problems.push('Node dependencies are not installed');
  if (!workflow.includes('git fetch --force --depth=1 origin refs/tags/v3.1.0:refs/tags/v3.1.0')) {
    problems.push('pinned local v3 tag is not fetched for shallow checkout');
  }
  if (!workflow.includes('target/e2e/'))
    problems.push('runner evidence is absent from artifact upload');
  for (const outcome of ['WORKSPACE_E2E_OUTCOME', 'APP_HEADLESS_OUTCOME']) {
    if (!workflow.includes(outcome) || !workflow.includes(`"$${outcome}" != success`)) {
      problems.push(`${outcome} is not recorded and enforced`);
    }
  }
  return problems;
}

try {
  const workflow = fs.readFileSync(workflowPath, 'utf8');
  const protectedArtifactsBefore = runnerArtifactSnapshot();
  assert.deepEqual(workflowProblems(workflow), [], 'native workflow must capture each suite once');
  for (const [id, mutate] of [
    [
      'raw-core-run',
      (source) =>
        source.replace(
          'node scripts/check-v3-parity.mjs --capture-v4-core',
          'cargo run --locked -p iyeris-e2e'
        ),
    ],
    [
      'duplicate-headless-capture',
      (source) =>
        source.replace(
          'node scripts/check-v3-parity.mjs --capture-v4-headless',
          'node scripts/check-v3-parity.mjs --capture-v4-headless\n        run: node scripts/check-v3-parity.mjs --capture-v4-headless'
        ),
    ],
    ['missing-node-install', (source) => source.replace('        run: npm ci\n', '')],
    [
      'missing-v3-tag-fetch',
      (source) =>
        source.replace(
          'git fetch --force --depth=1 origin refs/tags/v3.1.0:refs/tags/v3.1.0',
          'git fetch origin refs/heads/main'
        ),
    ],
    ['missing-evidence-upload', (source) => source.replace('            target/e2e/\n', '')],
  ]) {
    assert.ok(
      workflowProblems(mutate(workflow)).length > 0,
      `${id} must fail the workflow contract`
    );
  }

  fs.writeFileSync(fakeSource, fakeAppSource);
  const compilation = run('rustc', ['--edition=2021', fakeSource, '-o', fakeBinary], process.env);
  assert.equal(compilation.status, 0, compilation.stderr || 'fake app compilation failed');
  copyIsolatedRunnerWorkspace(isolatedRepo);
  const isolatedRunnerPath = path.join(isolatedRepo, 'scripts', 'check-app-headless.mjs');

  const earlyTarget = path.join(temporaryRoot, 'early-target');
  const earlyArtifact = path.join(earlyTarget, 'e2e', 'app-artifact.json');
  const isolatedEarlyArtifact = path.join(isolatedRepo, 'target', 'e2e', 'app-artifact.json');
  fs.mkdirSync(path.dirname(earlyArtifact), { recursive: true });
  fs.mkdirSync(path.dirname(isolatedEarlyArtifact), { recursive: true });
  const sentinel = '{"priorArtifact":"preserve"}\n';
  fs.writeFileSync(earlyArtifact, sentinel);
  fs.writeFileSync(isolatedEarlyArtifact, sentinel);
  for (const args of [['--help'], ['--unknown-option'], ['--scenario'], ['--scenario=']]) {
    const earlyExit = run(
      process.execPath,
      [isolatedRunnerPath, ...args, `--app-binary=${fakeBinary}`],
      {
        ...process.env,
        CARGO_TARGET_DIR: earlyTarget,
        IYERIS_FAKE_APP_LOG: invocationLog,
        IYERIS_FAKE_APP_MODE: 'ordinary-failure',
      },
      isolatedRepo
    );
    assert.ok(
      args[0] === '--help' ? earlyExit.status === 0 : earlyExit.status === 2,
      `${args.join(' ')} must exit before build or render`
    );
    assert.equal(fs.readFileSync(earlyArtifact, 'utf8'), sentinel);
    assert.equal(fs.readFileSync(isolatedEarlyArtifact, 'utf8'), sentinel);
    assert.ok(!fs.existsSync(invocationLog), `${args.join(' ')} must not launch the app`);
  }

  const unavailable = run(
    process.execPath,
    [isolatedRunnerPath, `--app-binary=${fakeBinary}`],
    {
      ...process.env,
      CARGO_TARGET_DIR: targetRoot,
      IYERIS_FAKE_APP_LOG: invocationLog,
      IYERIS_FAKE_APP_MODE: 'backend-unavailable',
    },
    isolatedRepo
  );
  assert.notEqual(unavailable.status, 0, 'unavailable native backend must fail the run');
  const unavailableArtifactPath = scratchArtifactPath('app-artifact.json');
  assert.ok(fs.existsSync(unavailableArtifactPath), 'unavailable backend must leave an artifact');
  const unavailableArtifact = JSON.parse(fs.readFileSync(unavailableArtifactPath, 'utf8'));
  assert.equal(unavailableArtifact.platform, process.platform);
  assert.equal(unavailableArtifact.backend?.status, 'unavailable');
  assert.match(unavailableArtifact.backend?.diagnostic ?? '', /Metal backend needs a Metal device/);
  assert.ok(unavailableArtifact.unexecutedScenarios?.length > 0);
  assert.ok(
    unavailableArtifact.unexecutedScenarios.every((scenario) => scenario.status === 'not-run')
  );
  const unexecutedIds = unavailableArtifact.unexecutedScenarios.map((scenario) => scenario.id);
  assert.equal(new Set(unexecutedIds).size, unexecutedIds.length);
  for (const scenario of unavailableArtifact.scenes) {
    assert.ok(unexecutedIds.includes(`scene:${scenario.name}`));
  }
  for (const scenario of unavailableArtifact.interactions) {
    assert.ok(unexecutedIds.includes(`interaction:${scenario.name}`));
  }
  for (const scenario of unavailableArtifact.browserFixture.cases) {
    assert.ok(unexecutedIds.includes(`browser:${scenario.name}`));
  }
  const host = { darwin: 'macos', win32: 'windows', linux: 'linux' }[process.platform];
  const ledger = JSON.parse(
    fs.readFileSync(path.join(isolatedRepo, 'docs', 'V3-PARITY-LEDGER.json'), 'utf8')
  );
  const omitted = new Set();
  for (const workflow of ledger.workflowRecords) {
    for (const requirement of workflow.evidence) {
      if (requirement.runner !== 'v4-headless' || !requirement.requiredHosts.includes(host))
        continue;
      for (const id of requirement.scenarios) {
        if (!unexecutedIds.includes(id)) omitted.add(id);
      }
    }
  }
  assert.deepEqual([...omitted], [], 'backend failure omitted required parity scenarios');
  assert.ok(unexecutedIds.includes('browser:compact-toolbar-dismiss'));
  assert.equal(unavailableArtifact.elevatedHelper.status, 'not-run');
  const unavailableInvocations = fs.readFileSync(invocationLog, 'utf8').trim().split(/\r?\n/);
  assert.equal(unavailableInvocations.length, 1, 'backend failure must stop after one app launch');

  fs.rmSync(invocationLog, { force: true });
  const ordinaryFailure = run(
    process.execPath,
    [isolatedRunnerPath, '--scenario=browser-sidebar-quick-access-', `--app-binary=${fakeBinary}`],
    {
      ...process.env,
      CARGO_TARGET_DIR: targetRoot,
      IYERIS_FAKE_APP_LOG: invocationLog,
      IYERIS_FAKE_APP_MODE: 'ordinary-failure',
    },
    isolatedRepo
  );
  assert.notEqual(ordinaryFailure.status, 0, 'ordinary application failures must remain failures');
  const ordinaryArtifactPath = scratchArtifactPath(
    'app-browser-sidebar-quick-access--artifact.json'
  );
  assert.ok(fs.existsSync(ordinaryArtifactPath), 'ordinary failure must leave its artifact');
  const ordinaryArtifact = JSON.parse(fs.readFileSync(ordinaryArtifactPath, 'utf8'));
  assert.equal(ordinaryArtifact.platform, process.platform);
  assert.equal(ordinaryArtifact.status, 'failed');
  assert.notEqual(ordinaryArtifact.backend?.status, 'unavailable');
  const ordinaryCases = ordinaryArtifact.browserFixture?.cases ?? [];
  assert.ok(
    ordinaryCases.length > 1,
    `ordinary failure must continue through matching cases; got ${ordinaryCases.length}: ${ordinaryFailure.stderr}`
  );
  assert.ok(ordinaryCases.every((scenario) => scenario.status !== 'not-run'));
  const ordinaryInvocations = fs.readFileSync(invocationLog, 'utf8').trim().split(/\r?\n/);
  assert.ok(ordinaryInvocations.length > 2, 'ordinary failure must not use the early backend exit');
  assert.deepEqual(
    runnerArtifactSnapshot(),
    protectedArtifactsBefore,
    'mock runner invocations must never change artifacts in the original checkout'
  );

  process.stdout.write('CI native evidence failure fixtures passed.\n');
} finally {
  fs.rmSync(temporaryRoot, { recursive: true, force: true });
}
