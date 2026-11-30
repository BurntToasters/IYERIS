import { inspectDynamicInputSources } from './v3-dynamic-input-source-proof.mjs';

function lineAt(text, offset) {
  return text.slice(0, offset).split('\n').length;
}

function actionCatalog(source) {
  const declaration = source.match(
    /export const HOME_QUICK_ACCESS_ITEMS\s*:[\s\S]*?=\s*\[([\s\S]*?)\n\];/
  );
  if (!declaration) return { status: 'unrecognized', values: [], sourceOffset: null };
  const body = declaration[1];
  const objectEntries = [...body.matchAll(/\{\s*action\s*:/g)];
  const values = [...body.matchAll(/\{\s*action:\s*(['"])([^'"]+)\1\s*,/g)].map(
    (match) => match[2]
  );
  const unique = new Set(values);
  if (
    objectEntries.length === 0 ||
    objectEntries.length !== values.length ||
    unique.size !== values.length
  ) {
    return {
      status: 'unrecognized',
      values,
      sourceOffset: declaration.index,
    };
  }
  return {
    status: 'classified',
    values,
    sourceOffset: declaration.index,
    sourceLine: lineAt(source, declaration.index),
  };
}

function actionExpressionOccurrence(occurrences, predicate) {
  const matches = occurrences.filter(predicate);
  return matches.length === 1 ? matches[0] : null;
}

function classifyHomeAction(source, occurrences, catalog, sourceProof) {
  const homeOccurrences = occurrences.filter((entry) => entry.source?.path === 'src/home.ts');
  const occurrence = actionExpressionOccurrence(
    occurrences,
    (entry) =>
      entry.source?.path === 'src/home.ts' &&
      entry.syntax === 'markup-attribute' &&
      entry.tag === 'input' &&
      entry.expression === '${item.action}'
  );
  const hasCatalogMap =
    /const HOME_QUICK_ACCESS_ITEMS_BY_ACTION\s*=\s*new Map\(\s*HOME_QUICK_ACCESS_ITEMS\.map\(\(item\)\s*=>\s*\[item\.action,\s*item\]\)\s*\)/.test(
      source
    );
  const hasReorderableRenderer =
    /function renderReorderableOptions\([\s\S]*?const itemsByAction = HOME_QUICK_ACCESS_ITEMS_BY_ACTION;[\s\S]*?data-action="\$\{item\.action\}"/.test(
      source
    );
  const status =
    catalog.status === 'classified' &&
    sourceProof.homeFiniteCatalog &&
    JSON.stringify(sourceProof.homeCatalogValues) === JSON.stringify(catalog.values) &&
    sourceProof.homeUsesFilteredCatalog &&
    occurrence &&
    hasCatalogMap &&
    hasReorderableRenderer &&
    homeOccurrences.length === 1
      ? 'classified'
      : 'unrecognized';
  return {
    id: 'home.customization-checkbox-action',
    kind: 'dynamic-data-action',
    status,
    sourcePath: 'src/home.ts',
    expression: occurrence?.expression ?? '${item.action}',
    source: occurrence?.source ?? null,
    finiteSourcePath: 'src/home.ts',
    finiteSourceSymbol: 'HOME_QUICK_ACCESS_ITEMS',
    finiteSourceLine: catalog.sourceLine ?? null,
    values: catalog.values,
    reason:
      status === 'classified'
        ? null
        : 'Home action markup or its finite catalog no longer matches the reviewed source pattern.',
  };
}

function classifySidebarAction(source, occurrences, catalog, sourceProof) {
  const sidebarOccurrences = occurrences.filter(
    (entry) => entry.source?.path === 'src/rendererSidebar.ts'
  );
  const occurrence = actionExpressionOccurrence(
    occurrences,
    (entry) =>
      entry.source?.path === 'src/rendererSidebar.ts' &&
      entry.syntax === 'dataset.action dynamic assignment' &&
      entry.expression === 'item.action'
  );
  const hasFiniteCatalogLookup =
    /const itemsByAction = new Map\(HOME_QUICK_ACCESS_ITEMS\.map\(\(item\)\s*=>\s*\[item\.action,\s*item\]\)\);/.test(
      source
    );
  const hasVisibleItemsGate =
    /const visibleItems = deps\.getVisibleSidebarQuickAccessItems\(\);[\s\S]*?const itemsByAction = new Map\(HOME_QUICK_ACCESS_ITEMS\.map\(\(item\)\s*=>\s*\[item\.action,\s*item\]\)\);[\s\S]*?visibleItems\.forEach\(\(item\)\s*=>\s*\{[\s\S]*?itemsByAction\.get\(item\.action\)/.test(
      source
    );
  const status =
    catalog.status === 'classified' &&
    sourceProof.homeFiniteCatalog &&
    sourceProof.sidebarUsesGuardedCatalog &&
    occurrence &&
    hasFiniteCatalogLookup &&
    hasVisibleItemsGate &&
    sidebarOccurrences.length === 1
      ? 'classified'
      : 'unrecognized';
  return {
    id: 'sidebar.quick-access-action',
    kind: 'dynamic-data-action',
    status,
    sourcePath: 'src/rendererSidebar.ts',
    expression: occurrence?.expression ?? 'item.action',
    source: occurrence?.source ?? null,
    finiteSourcePath: 'src/home.ts',
    finiteSourceSymbol: 'HOME_QUICK_ACCESS_ITEMS',
    finiteSourceLine: catalog.sourceLine ?? null,
    values: catalog.values,
    reason:
      status === 'classified'
        ? null
        : 'Sidebar action assignment or its finite Home action lookup no longer matches the reviewed source pattern.',
  };
}

function parseCommandUnion(source) {
  const functionStart = source.indexOf('async function runFileOperationWithConflictResolution(');
  if (functionStart < 0) return { status: 'unrecognized', values: [], sourceOffset: null };
  const headerEnd = source.indexOf(') {', functionStart);
  if (headerEnd < 0) return { status: 'unrecognized', values: [], sourceOffset: functionStart };
  const header = source.slice(functionStart, headerEnd);
  const declaration = header.match(/\bcommand\s*:\s*([^,\n]+)/);
  if (!declaration) return { status: 'unrecognized', values: [], sourceOffset: functionStart };
  const union = declaration[1].trim();
  const values = [...union.matchAll(/'([^']+)'/g)].map((match) => match[1]);
  if (!/^'[^']+'(?:\s*\|\s*'[^']+')*$/.test(union) || !values.length) {
    return { status: 'unrecognized', values: [], sourceOffset: functionStart };
  }
  return {
    status: new Set(values).size === values.length ? 'classified' : 'unrecognized',
    values,
    sourceOffset: functionStart + declaration.index,
  };
}

function classifyFileOperationCommand(source, invocations, sourceProof) {
  const matches = invocations.filter(
    (entry) => entry.source?.path === 'src/tauri-api.ts' && entry.expression === 'command'
  );
  const occurrence = matches.length === 1 ? matches[0] : null;
  const union = parseCommandUnion(source);
  const hasTypedInvocation =
    /await invoke\(command,\s*\{\s*sourcePaths,\s*destPath,\s*conflictBehavior: behavior/.test(
      source
    );
  const status =
    union.status === 'classified' &&
    sourceProof.tauriUsesTypedFunctionInvocation &&
    occurrence &&
    hasTypedInvocation &&
    invocations.length === 1
      ? 'classified'
      : 'unrecognized';
  return {
    id: 'tauri.file-operation-command',
    kind: 'dynamic-renderer-invocation',
    status,
    sourcePath: 'src/tauri-api.ts',
    expression: occurrence?.expression ?? 'command',
    source: occurrence?.source ?? null,
    finiteSourcePath: 'src/tauri-api.ts',
    finiteSourceSymbol: 'runFileOperationWithConflictResolution command parameter',
    finiteSourceLine: union.sourceOffset === null ? null : lineAt(source, union.sourceOffset),
    values: union.values,
    reason:
      status === 'classified'
        ? null
        : 'The renderer invocation or its literal command union no longer matches the reviewed source pattern.',
  };
}

export function classifyDynamicInputs({
  homeSource,
  sidebarSource,
  tauriApiSource,
  dynamicDataActions,
  dynamicRendererInvocations,
}) {
  const catalog = actionCatalog(homeSource);
  const sourceProof = inspectDynamicInputSources(homeSource, sidebarSource, tauriApiSource);
  const classifications = [
    classifyHomeAction(homeSource, dynamicDataActions, catalog, sourceProof),
    classifySidebarAction(sidebarSource, dynamicDataActions, catalog, sourceProof),
    classifyFileOperationCommand(tauriApiSource, dynamicRendererInvocations, sourceProof),
  ];
  const lineFor = (source) => source?.lineStart ?? source?.line ?? '?';
  const knownSources = new Set(
    classifications
      .filter((entry) => entry.source)
      .map((entry) => `${entry.source.path}\0${lineFor(entry.source)}\0${entry.expression}`)
  );
  const observedOccurrences = [
    ...dynamicDataActions.map((entry) => ({
      kind: 'dynamic-data-action',
      expression: entry.expression,
      source: entry.source,
    })),
    ...dynamicRendererInvocations.map((entry) => ({
      kind: 'dynamic-renderer-invocation',
      expression: entry.expression,
      source: entry.source,
    })),
  ];
  const unclassifiedOccurrences = observedOccurrences.filter(
    (entry) =>
      !knownSources.has(`${entry.source?.path}\0${lineFor(entry.source)}\0${entry.expression}`)
  );
  return {
    schemaVersion: 1,
    status:
      classifications.every((entry) => entry.status === 'classified') &&
      unclassifiedOccurrences.length === 0
        ? 'classified'
        : 'open',
    classifications,
    unclassifiedOccurrences,
    behaviorVerified: false,
    evidenceLimit:
      'Finite source classification is inventory evidence only. It does not prove a generated control or command is reachable, invoked, persisted, or behaviorally equivalent; workflow runner and host evidence remains required.',
  };
}

export function validateDynamicInputMappings(
  dynamicInputs,
  mappings,
  workflowIds,
  workflowRecords = []
) {
  const problems = [];
  if (!dynamicInputs || dynamicInputs.schemaVersion !== 1) {
    return ['dynamic input source classifications are missing or malformed'];
  }
  if (dynamicInputs.behaviorVerified !== false) {
    problems.push('static dynamic input classifications cannot mark behavior verified');
  }
  if (!dynamicInputs.evidenceLimit) {
    problems.push('dynamic input classifications omit their behavior evidence limit');
  }
  const expected = mappings && typeof mappings === 'object' ? mappings : {};
  const observed = new Map(
    (Array.isArray(dynamicInputs.classifications) ? dynamicInputs.classifications : []).map(
      (entry) => [entry.id, entry]
    )
  );
  for (const [id, mapping] of Object.entries(expected)) {
    const current = observed.get(id);
    if (!current) {
      problems.push(`dynamic input ${id} is missing from current source classification`);
      continue;
    }
    if (current.status !== 'classified') {
      problems.push(
        `dynamic input ${id} remains open: ${current.reason ?? 'source is unrecognized'}`
      );
    }
    for (const field of [
      'kind',
      'sourcePath',
      'expression',
      'finiteSourcePath',
      'finiteSourceSymbol',
    ]) {
      if (current[field] !== mapping[field]) {
        problems.push(
          `dynamic input ${id} ${field} differs from its source-checked ledger mapping`
        );
      }
    }
    if (JSON.stringify(current.values) !== JSON.stringify(mapping.values)) {
      problems.push(
        `dynamic input ${id} finite value set changed from its reviewed ledger mapping`
      );
    }
    const currentValues = [...(current.values ?? [])].sort();
    const mappedValues = Object.keys(mapping.workflowByValue ?? {}).sort();
    if (JSON.stringify(currentValues) !== JSON.stringify(mappedValues)) {
      problems.push(`dynamic input ${id} has an unmapped or obsolete finite value`);
    }
    for (const workflowId of Object.values(mapping.workflowByValue ?? {})) {
      if (!workflowIds.has(workflowId)) {
        problems.push(`dynamic input ${id} points at unknown workflow ${workflowId}`);
      } else if (
        !workflowRecords
          .find((workflow) => workflow.id === workflowId)
          ?.evidence?.some((requirement) => requirement.runner === 'v4-headless')
      ) {
        problems.push(
          `dynamic input ${id} workflow ${workflowId} has no v4 behavior evidence requirement`
        );
      }
    }
    if (mapping.behaviorEvidenceRequired !== true) {
      problems.push(`dynamic input ${id} does not retain its behavior evidence requirement`);
    }
  }
  for (const id of observed.keys()) {
    if (!Object.hasOwn(expected, id)) {
      problems.push(`dynamic input ${id} has no reviewed ledger mapping`);
    }
  }
  for (const occurrence of dynamicInputs.unclassifiedOccurrences ?? []) {
    problems.push(
      `unclassified dynamic ${occurrence.kind ?? 'input'} at ${occurrence.source?.path ?? '<unknown>'}:${occurrence.source?.line ?? '?'} remains open`
    );
  }
  if (dynamicInputs.status !== 'classified') {
    problems.push('one or more dynamic input occurrences remain source-unrecognized');
  }
  return problems;
}
