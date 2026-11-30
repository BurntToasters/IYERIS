import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { validateDynamicInputMappings } from './v3-dynamic-inputs.mjs';

export const ledgerPath = 'docs/V3-PARITY-LEDGER.json';
export const evidencePath = 'target/e2e/v3-parity-candidate-evidence.json';

export const evidenceRunners = Object.freeze({
  'v3-reference': {
    outputPath: 'target/e2e/v3-reference/browser-smoke-artifact.json',
    kind: 'v3-reference',
  },
  'v4-headless': { outputPath: 'target/e2e/app-artifact.json', kind: 'v4-headless' },
  'v4-core': { outputPath: 'target/e2e/core-artifact.json', kind: 'v4-core' },
});

const validHosts = new Set(['macos', 'windows', 'linux']);
const skipStatus = new Set(['skip', 'skipped', 'not-run', 'not_run', 'pending']);
const excludedDirectoryNames = new Set(['.git', 'node_modules', 'target', 'dist', 'coverage']);
const candidateDirectories = [
  'src',
  'src-tauri/src',
  'crates/iyeris-app',
  'crates/iyeris-core',
  'crates/iyeris-e2e',
];
const candidateFiles = [
  'Cargo.toml',
  'Cargo.lock',
  'package.json',
  'scripts/check-app-headless.mjs',
  'scripts/check-v3-parity.mjs',
  'scripts/check-v3-parity-ledger.mjs',
  'scripts/v3-dynamic-inputs.mjs',
  'scripts/v3-dynamic-input-source-proof.mjs',
  'scripts/check-v3-parity-dynamic-input-fixtures.mjs',
  'scripts/check-v3-parity-evidence-failure-fixtures.mjs',
  'scripts/check-ci-native-evidence-failure-fixtures.mjs',
  'scripts/syntax-color-evidence.mjs',
  'scripts/parity-dynamic-input-failure-fixtures.json',
  'scripts/smoke-browser.js',
  'scripts/smoke-pdf-loading.mjs',
  'docs/V3-PARITY-LEDGER.json',
  '.cargo/config.toml',
  'rust-toolchain',
  'rust-toolchain.toml',
];

export function sha256(content) {
  return createHash('sha256').update(content).digest('hex');
}

export function fingerprint(records) {
  return sha256(
    records
      .map((record) => `${record.path}\0${record.sha256}\n`)
      .sort()
      .join('')
  );
}

export function normalizeHost(value) {
  if (value === 'darwin' || value === 'macos') return 'macos';
  if (value === 'win32' || value === 'windows') return 'windows';
  if (value === 'linux') return 'linux';
  return null;
}

const runnerScenarioNamespaces = Object.freeze({
  'v3-reference': new Set(['suite']),
  'v4-headless': new Set(['scene', 'interaction', 'browser']),
  'v4-core': new Set(['step']),
});

export function scenarioNamespaceMatchesRunner(runner, scenarioId) {
  const allowed = runnerScenarioNamespaces[runner];
  if (!allowed || typeof scenarioId !== 'string') return false;
  const separator = scenarioId.indexOf(':');
  return separator > 0 && allowed.has(scenarioId.slice(0, separator));
}

export function evidenceArchivePath(runner, host, fingerprintSha256) {
  if (
    !evidenceRunners[runner] ||
    !validHosts.has(host) ||
    !/^[0-9a-f]{64}$/.test(fingerprintSha256 || '')
  ) {
    return null;
  }
  return `target/e2e/v3-parity-evidence/${runner}/${host}-${fingerprintSha256}.json`;
}

function collectDirectoryFiles(root, relativeDirectory) {
  const absolute = path.join(root, relativeDirectory);
  if (!fs.existsSync(absolute)) return [];
  return fs.readdirSync(absolute, { withFileTypes: true }).flatMap((entry) => {
    if (entry.isSymbolicLink()) return [];
    const relativePath = `${relativeDirectory}/${entry.name}`;
    if (entry.isDirectory()) {
      if (excludedDirectoryNames.has(entry.name)) return [];
      return collectDirectoryFiles(root, relativePath);
    }
    return entry.isFile() ? [relativePath] : [];
  });
}

export function collectCandidateIdentity(root, headCommit, headTree) {
  const candidatePaths = new Set(
    candidateFiles.filter((relativePath) => fs.existsSync(path.join(root, relativePath)))
  );
  for (const directory of candidateDirectories) {
    for (const relativePath of collectDirectoryFiles(root, directory))
      candidatePaths.add(relativePath);
  }
  for (const relativePath of [
    'scripts/check-v3-parity.mjs',
    'scripts/check-v3-parity-artifact.mjs',
    'scripts/check-v3-parity-ledger.mjs',
  ]) {
    if (fs.existsSync(path.join(root, relativePath))) candidatePaths.add(relativePath);
  }
  const inputs = [...candidatePaths].sort().map((relativePath) => ({
    path: relativePath,
    sha256: sha256(fs.readFileSync(path.join(root, relativePath))),
  }));
  const inputFingerprintSha256 = fingerprint(inputs);
  const candidateFingerprintSha256 = sha256(
    `${headCommit || '<no-head>'}\0${headTree || '<no-tree>'}\0${inputFingerprintSha256}`
  );
  return {
    headCommit: headCommit || null,
    headTree: headTree || null,
    inputFingerprintSha256,
    candidateFingerprintSha256,
    inputs,
  };
}

function scenarioResult(id, value) {
  if (!value || typeof value !== 'object') return { id, status: 'invalid' };
  const explicitStatus = typeof value.status === 'string' ? value.status.toLowerCase() : null;
  const skipped = value.skipped === true || (explicitStatus && skipStatus.has(explicitStatus));
  const statusPassed = explicitStatus === 'passed';
  const statusFailed = explicitStatus === 'failed';
  const flagPassed = value.ok === true || value.passed === true;
  const flagFailed = value.ok === false || value.passed === false;
  if (
    ((statusPassed || flagPassed) && (statusFailed || flagFailed || skipped)) ||
    (skipped && statusFailed)
  ) {
    return { id, status: 'invalid' };
  }
  if (skipped) {
    return { id, status: 'skipped' };
  }
  if (statusPassed || flagPassed) return { id, status: 'passed' };
  if (flagFailed || statusFailed) {
    return { id, status: 'failed' };
  }
  return { id, status: 'invalid' };
}

export function extractRunnerScenarios(runner, artifact) {
  if (runner === 'v3-reference') {
    if (!Array.isArray(artifact?.suites)) return [];
    return artifact.suites.map((suite) => {
      const id = `suite:${suite.mode}`;
      const validPass = artifact.status === 'passed' && artifact.passed === true;
      const explicit = scenarioResult(id, suite);
      if (explicit.status === 'skipped' || explicit.status === 'failed') return explicit;
      return { id, status: validPass ? 'passed' : 'failed' };
    });
  }
  if (runner === 'v4-headless') {
    const output = [];
    for (const [key, prefix] of [
      ['scenes', 'scene'],
      ['interactions', 'interaction'],
    ]) {
      if (!Array.isArray(artifact?.[key])) return [];
      for (const item of artifact[key]) output.push(scenarioResult(`${prefix}:${item.name}`, item));
    }
    if (!Array.isArray(artifact?.browserFixture?.cases)) return [];
    for (const item of artifact.browserFixture.cases) {
      output.push(scenarioResult(`browser:${item.name}`, item));
    }
    return output;
  }
  if (runner === 'v4-core') {
    if (!Array.isArray(artifact?.steps)) return [];
    return artifact.steps.map((step) => scenarioResult(`step:${step.name}`, step));
  }
  return [];
}

function inventoryCollections(artifact) {
  return {
    controls: (artifact.ui?.controls || []).map(
      (item) => `${item.context}|${item.tag}|${item.id}|${item.inputType || ''}`
    ),
    settings: (artifact.ui?.v3SettingsMappings || []).map(
      (item) => `${item.controlId}|${item.settingField}`
    ),
    actions: (artifact.ui?.dataActionInventory?.occurrences || []).map(
      (item) =>
        `${item.value}|${item.context}|${item.source?.path}:${item.source?.line}:${item.source?.column}`
    ),
    paletteCommands: (artifact.ui?.commandPalette?.v3Ids || []).map((item) => item.id),
    shortcuts: (artifact.shortcuts?.v3?.definitions || []).map((item) => item.id),
    nativeRegistrations: (artifact.native?.v3?.registrations || []).map(
      (item) => `${item.module}|${item.command}`
    ),
    rendererInvocations: (artifact.native?.v3?.rendererInvocations || []).map(
      (item) => `${item.command}|${item.source?.path}:${item.source?.lineStart}`
    ),
  };
}

function readEvidenceArchive(root, run) {
  const fingerprintSha256 =
    run?.runner === 'v3-reference'
      ? run.referenceFingerprintSha256
      : run?.candidateFingerprintSha256;
  const expectedPath = evidenceArchivePath(run?.runner, run?.host, fingerprintSha256);
  if (!expectedPath || run.artifactPath !== expectedPath) {
    return { error: 'arbitrary evidence artifact path rejected' };
  }
  const fullPath = path.join(root, expectedPath);
  if (!fs.existsSync(fullPath)) return { error: `missing evidence artifact ${expectedPath}` };
  try {
    const bytes = fs.readFileSync(fullPath);
    return {
      config: evidenceRunners[run.runner],
      bytes,
      sha256: sha256(bytes),
      artifact: JSON.parse(bytes.toString('utf8')),
    };
  } catch (error) {
    return { error: `invalid evidence artifact ${expectedPath}: ${error.message}` };
  }
}

function validateRun(root, artifact, run, candidateIdentity, referenceFingerprintSha256) {
  const problems = [];
  const config = evidenceRunners[run?.runner];
  if (!config) return { valid: false, problems: ['unknown evidence runner'] };
  if (!validHosts.has(run.host)) problems.push('host is not one of macos/windows/linux');
  if (!Number.isInteger(run.runnerExitCode) || run.runnerExitCode !== 0)
    problems.push('runner did not exit successfully');
  if (run.status !== 'passed') problems.push(`run status is ${String(run.status)}`);
  if (!Number.isFinite(Date.parse(run.completedAt || '')))
    problems.push('completedAt is missing or invalid');
  if (run.runner === 'v3-reference') {
    if (run.candidateFingerprintSha256 !== null)
      problems.push('reference evidence must not claim a v4 candidate fingerprint');
    if (run.referenceFingerprintSha256 !== referenceFingerprintSha256)
      problems.push('reference source fingerprint is stale or incorrect');
    if (artifact.reference?.v3WorkingSource?.matchesTaggedSource !== true)
      problems.push('current v3 working sources differ from the tagged reference');
  } else {
    if (run.candidateFingerprintSha256 !== candidateIdentity.candidateFingerprintSha256)
      problems.push('candidate fingerprint is stale');
    if (run.referenceFingerprintSha256 !== null)
      problems.push('candidate evidence cannot claim a v3 reference fingerprint');
  }
  const current = readEvidenceArchive(root, run);
  if (current.error) problems.push(current.error);
  else {
    if (run.artifactSha256 !== current.sha256)
      problems.push('artifact digest is stale or does not match the archived runner output');
    if (run.runner === 'v3-reference') {
      const artifactHost = normalizeHost(current.artifact.platform);
      if (artifactHost !== run.host)
        problems.push('reference artifact platform does not match captured host');
      if (current.artifact.status !== 'passed' || current.artifact.passed !== true)
        problems.push('reference runner did not pass');
    } else if (run.runner === 'v4-headless') {
      if (normalizeHost(current.artifact.platform) !== run.host)
        problems.push('headless artifact platform does not match captured host');
    } else if (run.runner === 'v4-core') {
      if (normalizeHost(current.artifact.os) !== run.host)
        problems.push('core artifact OS does not match captured host');
    }
    const actualScenarios = extractRunnerScenarios(run.runner, current.artifact);
    const actualIds = actualScenarios.map((scenario) => scenario.id).sort();
    const recorded = Array.isArray(run.scenarios) ? run.scenarios : [];
    const recordedIds = recorded.map((scenario) => scenario?.id).sort();
    if (JSON.stringify(actualIds) !== JSON.stringify(recordedIds))
      problems.push('scenario set is missing, extra, or unknown');
    const actualById = new Map(actualScenarios.map((scenario) => [scenario.id, scenario.status]));
    for (const scenario of recorded) {
      if (!scenario || typeof scenario.id !== 'string') {
        problems.push('scenario record has no stable id');
        continue;
      }
      const actualStatus = actualById.get(scenario.id);
      if (!actualStatus) problems.push(`unknown scenario ${scenario.id}`);
      else if (scenario.status !== actualStatus)
        problems.push(`scenario ${scenario.id} status does not match runner artifact`);
      else if (scenario.status !== 'passed')
        problems.push(`scenario ${scenario.id} is ${scenario.status}`);
    }
  }
  return { valid: problems.length === 0, problems };
}

function checkLedgerShape(ledger, root) {
  const problems = [];
  if (ledger.schemaVersion !== 1) problems.push('ledger schemaVersion must be 1');
  if (
    ledger.reference?.tag !== 'v3.1.0' ||
    ledger.reference?.commit !== 'd3c37d040540623bac3e9f5a0ff2075bd65dcec0'
  ) {
    problems.push('ledger v3 reference must identify the pinned v3.1.0 source');
  }
  if (!Array.isArray(ledger.failureFirstAcceptance) || ledger.failureFirstAcceptance.length < 10) {
    problems.push('failure-first acceptance inventory is missing');
  }
  if (!Array.isArray(ledger.workflowRecords) || ledger.workflowRecords.length === 0)
    problems.push('workflowRecords is empty');
  const workflowIds = new Set();
  for (const workflow of ledger.workflowRecords || []) {
    if (typeof workflow.id !== 'string' || workflowIds.has(workflow.id))
      problems.push('workflow id is missing or duplicated');
    workflowIds.add(workflow.id);
    if (!workflow.expectedOutcome) problems.push(`${workflow.id}: expected outcome is missing`);
    if (!Array.isArray(workflow.v3EntryPoints) || workflow.v3EntryPoints.length === 0)
      problems.push(`${workflow.id}: v3 entry points are missing`);
    for (const entry of workflow.v3EntryPoints || []) {
      const entryPath = entry?.path;
      const absolutePath = typeof entryPath === 'string' ? path.resolve(root, entryPath) : '';
      if (
        !entryPath ||
        path.isAbsolute(entryPath) ||
        path.relative(root, absolutePath).startsWith('..') ||
        !fs.existsSync(absolutePath)
      ) {
        problems.push(`${workflow.id}: invalid v3 entry point ${String(entryPath)}`);
        continue;
      }
      if (Array.isArray(entry.symbols)) {
        const source = fs.readFileSync(absolutePath, 'utf8');
        for (const symbol of entry.symbols) {
          if (typeof symbol !== 'string' || !source.includes(symbol)) {
            problems.push(
              `${workflow.id}: ${entryPath} does not contain entry symbol ${String(symbol)}`
            );
          }
        }
      }
    }
    if (
      !workflow.platformApplicability ||
      !workflow.platformApplicability.macos ||
      !workflow.platformApplicability.windows ||
      !workflow.platformApplicability.linux
    ) {
      problems.push(`${workflow.id}: platform applicability must name macos, windows, and linux`);
    }
    if (
      !workflow.v4Equivalent?.status ||
      !Array.isArray(workflow.v4Equivalent?.entryPoints) ||
      !workflow.v4Equivalent?.note
    ) {
      problems.push(`${workflow.id}: v4 equivalent/status/entry points are incomplete`);
    }
    for (const entryPath of workflow.v4Equivalent?.entryPoints || []) {
      const absolutePath = typeof entryPath === 'string' ? path.resolve(root, entryPath) : '';
      if (
        !entryPath ||
        path.isAbsolute(entryPath) ||
        path.relative(root, absolutePath).startsWith('..') ||
        !fs.existsSync(absolutePath)
      ) {
        problems.push(`${workflow.id}: invalid v4 equivalent entry point ${String(entryPath)}`);
      }
    }
    if (!Array.isArray(workflow.inputMethods) || workflow.inputMethods.length === 0)
      problems.push(`${workflow.id}: input methods are missing`);
    if (!Array.isArray(workflow.evidence))
      problems.push(`${workflow.id}: evidence requirements are missing`);
    for (const requirement of workflow.evidence || []) {
      if (!evidenceRunners[requirement.runner])
        problems.push(`${workflow.id}: unsupported evidence runner ${requirement.runner}`);
      if (!Array.isArray(requirement.scenarios) || requirement.scenarios.length === 0)
        problems.push(`${workflow.id}: evidence scenario list is empty`);
      if (
        !Array.isArray(requirement.requiredHosts) ||
        requirement.requiredHosts.length === 0 ||
        requirement.requiredHosts.some((host) => !validHosts.has(host))
      ) {
        problems.push(`${workflow.id}: evidence hosts are invalid or empty`);
      }
      for (const scenarioId of requirement.scenarios || []) {
        if (!scenarioNamespaceMatchesRunner(requirement.runner, scenarioId)) {
          problems.push(
            `${workflow.id}: scenario namespace for ${scenarioId} does not match ${requirement.runner}`
          );
        }
      }
    }
  }
  for (const [kind, mappings] of Object.entries(ledger.inventoryMappings || {})) {
    if (!mappings || typeof mappings !== 'object' || Array.isArray(mappings)) {
      problems.push(`${kind}: inventory map must be an object keyed by source inventory key`);
      continue;
    }
    for (const [key, workflowId] of Object.entries(mappings)) {
      if (!workflowIds.has(workflowId))
        problems.push(`${kind}: ${key} points at an unknown workflow`);
    }
  }
  const dynamicMappings = ledger.dynamicInputMappings;
  if (!dynamicMappings || typeof dynamicMappings !== 'object' || Array.isArray(dynamicMappings)) {
    problems.push('dynamicInputMappings must be an object keyed by classification id');
  } else {
    for (const [id, mapping] of Object.entries(dynamicMappings)) {
      if (
        !mapping ||
        !mapping.sourcePath ||
        !mapping.expression ||
        !mapping.finiteSourcePath ||
        !mapping.finiteSourceSymbol ||
        !Array.isArray(mapping.values) ||
        mapping.values.length === 0 ||
        !mapping.workflowByValue ||
        typeof mapping.workflowByValue !== 'object' ||
        Array.isArray(mapping.workflowByValue) ||
        typeof mapping.evidenceLimit !== 'string' ||
        mapping.evidenceLimit.length === 0
      ) {
        problems.push(
          `dynamic input ${id}: source mapping, finite values, workflows, or evidence limit is incomplete`
        );
        continue;
      }
      if (new Set(mapping.values).size !== mapping.values.length) {
        problems.push(`dynamic input ${id}: finite value list contains duplicates`);
      }
      if (mapping.behaviorEvidenceRequired !== true) {
        problems.push(`dynamic input ${id}: behavior evidence must remain required`);
      }
    }
    if (Object.keys(dynamicMappings).length === 0) {
      problems.push('dynamicInputMappings is empty');
    }
  }
  return { workflowIds, problems };
}

export function evaluateLedger({ root, artifact, ledger, evidence, candidateIdentity }) {
  const shape = checkLedgerShape(ledger, root);
  const problems = [...shape.problems];
  const currentInventory = inventoryCollections(artifact);
  const mappingResults = {};
  if (artifact.reference?.v3WorkingSource?.matchesTaggedSource !== true) {
    problems.push(
      `${artifact.reference?.v3WorkingSource?.differenceCount ?? 'unknown'} v3 product source difference(s) from the pinned reference need reconciliation`
    );
  }
  for (const [kind, current] of Object.entries(currentInventory)) {
    const mappings = ledger.inventoryMappings?.[kind] || {};
    const mapped = Object.keys(mappings);
    const currentSet = new Set(current);
    const mappedSet = new Set(mapped);
    const unmatched = [...currentSet].filter((key) => !mappedSet.has(key)).sort();
    const obsolete = [...mappedSet].filter((key) => !currentSet.has(key)).sort();
    const duplicates = [];
    if (unmatched.length)
      problems.push(`${kind}: ${unmatched.length} inventoried input(s) are unmatched`);
    if (obsolete.length)
      problems.push(
        `${kind}: ${obsolete.length} ledger mapping(s) no longer exist in the source inventory`
      );
    if (duplicates.length) problems.push(`${kind}: duplicate ledger mapping(s) exist`);
    mappingResults[kind] = {
      current: current.length,
      mapped: mapped.length,
      unmatched,
      obsolete,
      duplicates,
    };
  }

  const dynamicInputProblems = validateDynamicInputMappings(
    artifact.dynamicInputs,
    ledger.dynamicInputMappings,
    shape.workflowIds,
    ledger.workflowRecords
  );
  problems.push(...dynamicInputProblems);
  mappingResults.dynamicInputs = {
    current: artifact.dynamicInputs?.classifications?.length ?? 0,
    mapped: Object.keys(ledger.dynamicInputMappings ?? {}).length,
    unmatched: dynamicInputProblems,
    status: dynamicInputProblems.length === 0 ? 'matched' : 'open',
    behaviorVerified: false,
  };

  const unkeyedCounts = artifact.ui?.unkeyedInteractiveControlCounts || {};
  const unkeyedControlCount = Object.values(unkeyedCounts).reduce(
    (sum, value) => sum + Number(value || 0),
    0
  );
  if (unkeyedControlCount > 0)
    problems.push(`${unkeyedControlCount} interactive control(s) have no stable identifier`);
  const candidateOnlyShortcutIds = artifact.shortcuts?.coverage?.onlyInV4 || [];
  const candidateOnlyPaletteIds = artifact.ui?.commandPalette?.coverage?.onlyInV4 || [];
  const v3ControlIds = new Set((artifact.ui?.controls || []).map((control) => control.id));
  const candidateOnlyControlIds = (artifact.ui?.v4KeyIdentifiers || []).filter(
    (id) => !v3ControlIds.has(id)
  );
  if (candidateOnlyShortcutIds.length)
    problems.push(`${candidateOnlyShortcutIds.length} v4-only shortcut input(s) need review`);
  if (candidateOnlyPaletteIds.length)
    problems.push(`${candidateOnlyPaletteIds.length} v4-only palette input(s) need review`);
  if (candidateOnlyControlIds.length)
    problems.push(
      `${candidateOnlyControlIds.length} v4 control identifier(s) lack a reviewed v3 input mapping`
    );
  if (artifact.native?.v4?.registrationStatus === 'not-applicable-rune-shell') {
    problems.push('v4 direct Rust operations are not statically inventoried');
  }

  const evidenceRuns = Array.isArray(evidence?.runs) ? evidence.runs : [];
  if (evidence && evidence.schemaVersion !== 1)
    problems.push('candidate evidence sidecar schemaVersion must be 1');
  if (evidence && !Array.isArray(evidence.runs))
    problems.push('candidate evidence sidecar runs must be an array');
  const validRuns = [];
  const rejectedRuns = [];
  for (const run of evidenceRuns) {
    const result = validateRun(
      root,
      artifact,
      run,
      candidateIdentity,
      artifact.reference?.v3TaggedSource?.sourceFingerprintSha256
    );
    if (result.valid) validRuns.push(run);
    else
      rejectedRuns.push({
        runner: run?.runner || '<unknown>',
        host: run?.host || '<unknown>',
        problems: result.problems,
      });
  }

  const workflowResults = [];
  for (const workflow of ledger.workflowRecords || []) {
    const open = [];
    const coverage = workflow.inventoryCoverage || {};
    for (const [kind, expectedCount] of Object.entries(coverage)) {
      const actualCount = Object.values(ledger.inventoryMappings?.[kind] || {}).filter(
        (workflowId) => workflowId === workflow.id
      ).length;
      if (!Number.isInteger(expectedCount) || expectedCount !== actualCount) {
        open.push(`inventory coverage mismatch: ${kind}`);
      }
    }
    for (const requirement of workflow.evidence || []) {
      for (const scenarioId of requirement.scenarios || []) {
        for (const host of requirement.requiredHosts || []) {
          const run = validRuns.find(
            (candidateRun) =>
              candidateRun.runner === requirement.runner &&
              candidateRun.host === host &&
              candidateRun.scenarios.some(
                (scenario) => scenario.id === scenarioId && scenario.status === 'passed'
              )
          );
          if (!run) open.push(`missing passing ${requirement.runner} ${scenarioId} on ${host}`);
        }
      }
    }
    for (const gate of workflow.manualGates || []) {
      open.push(`manual gate ${gate.id} open: ${gate.reason}`);
    }
    workflowResults.push({
      id: workflow.id,
      name: workflow.name,
      complete: open.length === 0,
      open,
    });
  }
  const openWorkflows = workflowResults.filter((workflow) => !workflow.complete);
  return {
    complete: problems.length === 0 && openWorkflows.length === 0,
    ledgerErrors: shape.problems,
    workflowCount: workflowResults.length,
    completeWorkflowCount: workflowResults.length - openWorkflows.length,
    openWorkflowCount: openWorkflows.length,
    workflowResults,
    mappingResults,
    evidence: {
      records: evidenceRuns.length,
      validRecords: validRuns.length,
      rejectedRecords: rejectedRuns,
      missingSidecar: evidence === null,
    },
    openReasons: problems,
  };
}

export function loadEvidence(root) {
  const fullPath = path.join(root, evidencePath);
  if (!fs.existsSync(fullPath)) return null;
  return JSON.parse(fs.readFileSync(fullPath, 'utf8'));
}
