import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { classifyDynamicInputs, validateDynamicInputMappings } from './v3-dynamic-inputs.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const fixturePath = path.join(root, 'scripts', 'parity-dynamic-input-failure-fixtures.json');
const fixture = JSON.parse(fs.readFileSync(fixturePath, 'utf8'));
const ledger = JSON.parse(
  fs.readFileSync(path.join(root, 'docs', 'V3-PARITY-LEDGER.json'), 'utf8')
);
const sourcePaths = ['src/home.ts', 'src/rendererSidebar.ts', 'src/tauri-api.ts'];
const workflowIds = new Set(ledger.workflowRecords.map((workflow) => workflow.id));

function sourceLine(source, offset) {
  return source.slice(0, offset).split('\n').length;
}

function collectDynamicDataActions(sources) {
  const occurrences = [];
  for (const relativePath of ['src/home.ts', 'src/rendererSidebar.ts']) {
    const source = sources[relativePath];
    const markupPattern = /<([a-z][a-z0-9:-]*)\b[^>]*\bdata-action="([^"]+)"[^>]*>/gi;
    for (const match of source.matchAll(markupPattern)) {
      if (!match[2].includes('${')) continue;
      occurrences.push({
        value: null,
        expression: match[2],
        tag: match[1].toLowerCase(),
        id: null,
        role: null,
        context: 'other',
        syntax: 'markup-attribute',
        source: {
          path: relativePath,
          line: sourceLine(source, match.index),
          column: 1,
        },
      });
    }
    if (relativePath !== 'src/rendererSidebar.ts') continue;
    const assignmentPattern = /\.dataset\.action\s*=\s*([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)/g;
    for (const match of source.matchAll(assignmentPattern)) {
      occurrences.push({
        value: null,
        expression: match[1],
        tag: null,
        id: null,
        role: null,
        context: 'sidebar',
        syntax: 'dataset.action dynamic assignment',
        source: { path: relativePath, line: sourceLine(source, match.index) },
      });
    }
  }
  return occurrences;
}

function collectDynamicRendererInvocations(sources) {
  const occurrences = [];
  const invocationPattern = /\binvoke(?:\s*<[^>]*>)?\s*\(/g;
  for (const relativePath of sourcePaths) {
    const source = sources[relativePath];
    for (const match of source.matchAll(invocationPattern)) {
      const afterCall = source.slice(match.index + match[0].length);
      if (/^\s*(['"])/.test(afterCall)) continue;
      const expression = afterCall.match(/^\s*([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)/);
      occurrences.push({
        expression: expression?.[1] ?? null,
        source: {
          path: relativePath,
          lineStart: sourceLine(source, match.index),
          lineEnd: sourceLine(source, match.index + match[0].length),
        },
      });
    }
  }
  return occurrences;
}

function classify(sources) {
  return classifyDynamicInputs({
    homeSource: sources['src/home.ts'],
    sidebarSource: sources['src/rendererSidebar.ts'],
    tauriApiSource: sources['src/tauri-api.ts'],
    dynamicDataActions: collectDynamicDataActions(sources),
    dynamicRendererInvocations: collectDynamicRendererInvocations(sources),
  });
}

function mappingProblems(dynamicInputs) {
  return validateDynamicInputMappings(
    dynamicInputs,
    ledger.dynamicInputMappings,
    workflowIds,
    ledger.workflowRecords
  );
}

const failures = [];
for (const scenario of fixture.cases) {
  const sources = Object.fromEntries(
    sourcePaths.map((relativePath) => [
      relativePath,
      fs.readFileSync(path.join(root, relativePath), 'utf8'),
    ])
  );
  for (const mutation of scenario.mutations) {
    const source = sources[mutation.path];
    const firstIndex = source.indexOf(mutation.find);
    if (firstIndex < 0 || source.indexOf(mutation.find, firstIndex + mutation.find.length) >= 0) {
      failures.push(`${scenario.id}: mutation fragment is absent or ambiguous in ${mutation.path}`);
      continue;
    }
    sources[mutation.path] =
      source.slice(0, firstIndex) +
      mutation.replace +
      source.slice(firstIndex + mutation.find.length);
  }

  const dynamicInputs = classify(sources);
  const problems = mappingProblems(dynamicInputs);
  if (scenario.expectedStatus === 'classified') {
    if (dynamicInputs.status !== 'classified') {
      failures.push(`${scenario.id}: baseline source classification is ${dynamicInputs.status}`);
    }
    if (problems.length) {
      failures.push(`${scenario.id}: baseline ledger comparison is open: ${problems.join('; ')}`);
    }
  } else {
    if (dynamicInputs.status !== 'open' && problems.length === 0) {
      failures.push(`${scenario.id}: changed source unexpectedly satisfied its reviewed mapping`);
    }
    if (
      scenario.expectedOpenClassification &&
      !problems.some((problem) => problem.includes(scenario.expectedOpenClassification))
    ) {
      failures.push(
        `${scenario.id}: expected ${scenario.expectedOpenClassification} to remain open`
      );
    }
  }
  if (
    dynamicInputs.behaviorVerified !== scenario.expectedBehaviorVerified &&
    scenario.expectedBehaviorVerified !== undefined
  ) {
    failures.push(`${scenario.id}: static classification changed behavior verification state`);
  }
  if (
    scenario.expectedClassifications &&
    JSON.stringify(dynamicInputs.classifications.map((entry) => entry.id).sort()) !==
      JSON.stringify([...scenario.expectedClassifications].sort())
  ) {
    failures.push(`${scenario.id}: expected classification ids are absent or duplicated`);
  }
}

if (failures.length) {
  process.stderr.write(`${failures.join('\n')}\n`);
  process.exitCode = 1;
} else {
  process.stdout.write(`Parity dynamic-input fixtures passed (${fixture.cases.length} cases).\n`);
}
