import assert from 'node:assert/strict';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import {
  evidenceArchivePath,
  collectCandidateIdentity,
  evaluateLedger,
  extractRunnerScenarios,
  sha256,
  scenarioNamespaceMatchesRunner,
} from './check-v3-parity-ledger.mjs';

const temporaryRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'iyeris-parity-evidence-fixtures-'));
const candidateFingerprint = 'c'.repeat(64);
const scenarioId = 'browser:windows-only-preference';

function writeJson(relativePath, value) {
  const destination = path.join(temporaryRoot, relativePath);
  fs.mkdirSync(path.dirname(destination), { recursive: true });
  fs.writeFileSync(destination, `${JSON.stringify(value, null, 2)}\n`);
  return destination;
}

function runnerArtifact(platform, includeScenario) {
  return {
    platform,
    scenes: [],
    interactions: [],
    browserFixture: {
      cases: includeScenario ? [{ name: 'windows-only-preference', ok: true }] : [],
    },
    reference: { v3WorkingSource: { matchesTaggedSource: true } },
    ui: {
      controls: [],
      v3SettingsMappings: [],
      dataActionInventory: { occurrences: [] },
      commandPalette: { v3Ids: [] },
      v4KeyIdentifiers: [],
      unkeyedInteractiveControlCounts: {},
    },
    shortcuts: {
      v3: { definitions: [] },
      v4: { settingIdDispatch: [] },
      coverage: { onlyInV4: [] },
    },
    native: {
      v3: { registrations: [], rendererInvocations: [] },
      v4: {},
    },
    dynamicInputs: {
      schemaVersion: 1,
      status: 'classified',
      behaviorVerified: false,
      evidenceLimit: 'Static classification does not replace runtime evidence.',
      classifications: [
        {
          id: 'fixture.dynamic',
          kind: 'dynamic-data-action',
          status: 'classified',
          sourcePath: 'src/home.ts',
          expression: '${fixture.action}',
          finiteSourcePath: 'src/home.ts',
          finiteSourceSymbol: 'FIXTURE_ACTIONS',
          values: ['fixture'],
        },
      ],
      unclassifiedOccurrences: [],
    },
  };
}

function fixtureLedger(requiredScenario = scenarioId) {
  return {
    schemaVersion: 1,
    reference: { tag: 'v3.1.0', commit: 'd3c37d040540623bac3e9f5a0ff2075bd65dcec0' },
    failureFirstAcceptance: Array.from({ length: 10 }, (_, index) => ({ id: `fixture-${index}` })),
    workflowRecords: [
      {
        id: 'windows-preference',
        name: 'Windows-only preference fixture',
        expectedOutcome: 'The host-specific scenario is captured on Windows.',
        v3EntryPoints: [{ path: 'src/home.ts' }],
        platformApplicability: { macos: 'n/a', windows: 'yes', linux: 'n/a' },
        v4Equivalent: {
          status: 'implemented',
          entryPoints: ['crates/iyeris-app/src/shell.rs'],
          note: 'Native preference implementation.',
        },
        inputMethods: ['keyboard'],
        evidence: [
          {
            runner: 'v4-headless',
            scenarios: [requiredScenario],
            requiredHosts: ['windows'],
          },
        ],
        inventoryCoverage: {},
        manualGates: [],
      },
    ],
    inventoryMappings: {
      controls: {},
      settings: {},
      actions: {},
      paletteCommands: {},
      shortcuts: {},
      nativeRegistrations: {},
      rendererInvocations: {},
    },
    dynamicInputMappings: {
      'fixture.dynamic': {
        kind: 'dynamic-data-action',
        sourcePath: 'src/home.ts',
        expression: '${fixture.action}',
        finiteSourcePath: 'src/home.ts',
        finiteSourceSymbol: 'FIXTURE_ACTIONS',
        values: ['fixture'],
        workflowByValue: { fixture: 'windows-preference' },
        evidenceLimit: 'Static classification does not replace runtime evidence.',
        behaviorEvidenceRequired: true,
      },
    },
  };
}

function captureWindowsEvidence(platform) {
  const artifact = runnerArtifact(platform, true);
  const artifactBytes = Buffer.from(`${JSON.stringify(artifact, null, 2)}\n`);
  const fingerprint = candidateFingerprint;
  const archivePath = evidenceArchivePath('v4-headless', 'windows', fingerprint);
  const archiveFile = path.join(temporaryRoot, archivePath);
  fs.mkdirSync(path.dirname(archiveFile), { recursive: true });
  fs.writeFileSync(archiveFile, artifactBytes);
  return {
    schemaVersion: 1,
    runs: [
      {
        runner: 'v4-headless',
        host: 'windows',
        status: 'passed',
        runnerExitCode: 0,
        completedAt: '2026-11-29T00:00:00.000Z',
        candidateFingerprintSha256: fingerprint,
        referenceFingerprintSha256: null,
        artifactPath: archivePath,
        artifactSha256: sha256(artifactBytes),
        scenarios: [{ id: scenarioId, status: 'passed' }],
      },
    ],
  };
}

try {
  fs.mkdirSync(path.join(temporaryRoot, 'src'), { recursive: true });
  fs.writeFileSync(path.join(temporaryRoot, 'src', 'home.ts'), '');
  fs.mkdirSync(path.join(temporaryRoot, 'crates', 'iyeris-app', 'src'), { recursive: true });
  fs.writeFileSync(path.join(temporaryRoot, 'crates', 'iyeris-app', 'src', 'shell.rs'), '');
  writeJson('target/e2e/app-artifact.json', runnerArtifact('macos', false));

  assert.equal(scenarioNamespaceMatchesRunner('v3-reference', 'suite:home'), true);
  assert.equal(scenarioNamespaceMatchesRunner('v4-core', 'step:preview'), true);
  assert.equal(scenarioNamespaceMatchesRunner('v4-headless', 'scene:list'), true);
  assert.equal(scenarioNamespaceMatchesRunner('v4-headless', 'interaction:click'), true);
  assert.equal(scenarioNamespaceMatchesRunner('v4-headless', 'browser:home'), true);
  assert.equal(scenarioNamespaceMatchesRunner('v4-headless', 'step:home'), false);

  const colorOraclePath = path.join(temporaryRoot, 'scripts', 'syntax-color-evidence.mjs');
  fs.mkdirSync(path.dirname(colorOraclePath), { recursive: true });
  fs.writeFileSync(colorOraclePath, 'export const oracle = "original";\n');
  const oracleIdentityBefore = collectCandidateIdentity(
    temporaryRoot,
    'h'.repeat(40),
    't'.repeat(40)
  );
  assert.ok(
    oracleIdentityBefore.inputs.some((input) => input.path === 'scripts/syntax-color-evidence.mjs'),
    'the syntax color oracle must be included in exact-candidate evidence identity'
  );
  fs.writeFileSync(colorOraclePath, 'export const oracle = "mutated";\n');
  const oracleIdentityAfter = collectCandidateIdentity(
    temporaryRoot,
    'h'.repeat(40),
    't'.repeat(40)
  );
  assert.notEqual(
    oracleIdentityAfter.candidateFingerprintSha256,
    oracleIdentityBefore.candidateFingerprintSha256,
    'changing the syntax color oracle must invalidate exact-candidate evidence'
  );

  assert.deepEqual(
    extractRunnerScenarios('v4-core', {
      steps: [{ name: 'contradiction', status: 'failed', ok: true }],
    }),
    [{ id: 'step:contradiction', status: 'invalid' }],
    'a failed step cannot pass because another result flag says ok'
  );
  assert.deepEqual(
    extractRunnerScenarios('v4-core', {
      steps: [{ name: 'contradiction', status: 'passed', passed: false }],
    }),
    [{ id: 'step:contradiction', status: 'invalid' }],
    'a passed step cannot pass when its passed flag disagrees'
  );

  // The real v3 smoke artifact records success globally; suite rows contain metrics, not status flags.
  assert.deepEqual(
    extractRunnerScenarios('v3-reference', {
      status: 'passed',
      passed: true,
      suites: [{ mode: 'grid', entries: 15000, maxMounted: 364, firstPaintMs: 52 }],
    }),
    [{ id: 'suite:grid', status: 'passed' }]
  );

  const candidateIdentity = { candidateFingerprintSha256: candidateFingerprint };
  const ledger = fixtureLedger();
  const correctHost = evaluateLedger({
    root: temporaryRoot,
    artifact: runnerArtifact('macos', false),
    ledger,
    evidence: captureWindowsEvidence('windows'),
    candidateIdentity,
  });
  assert.equal(correctHost.workflowResults[0]?.complete, true);
  assert.deepEqual(correctHost.workflowResults[0]?.open, []);

  const mismatchedHost = evaluateLedger({
    root: temporaryRoot,
    artifact: runnerArtifact('macos', false),
    ledger,
    evidence: captureWindowsEvidence('linux'),
    candidateIdentity,
  });
  assert.equal(mismatchedHost.workflowResults[0]?.complete, false);
  assert.ok(
    mismatchedHost.evidence.rejectedRecords.some((record) =>
      record.problems.some((problem) => problem.includes('headless artifact platform'))
    )
  );

  const wrongNamespace = evaluateLedger({
    root: temporaryRoot,
    artifact: runnerArtifact('macos', false),
    ledger: fixtureLedger('step:windows-only-preference'),
    evidence: captureWindowsEvidence('windows'),
    candidateIdentity,
  });
  assert.ok(wrongNamespace.ledgerErrors.some((problem) => problem.includes('scenario namespace')));

  process.stdout.write('Parity evidence failure fixtures passed.\n');
} finally {
  fs.rmSync(temporaryRoot, { recursive: true, force: true });
}
