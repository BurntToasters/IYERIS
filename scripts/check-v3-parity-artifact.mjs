import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  collectCandidateIdentity,
  evaluateLedger,
  loadEvidence,
} from './check-v3-parity-ledger.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const artifactPath = path.join(root, 'target', 'e2e', 'v3-parity.json');
const artifact = JSON.parse(fs.readFileSync(artifactPath, 'utf8'));
const testPathPattern = /(^|\/)(__tests__|tests)(\/|$)|\.(test|spec)\./i;
const rendererSourceExtensionPattern = /\.(?:[cm]?[jt]sx?|css|html|json|svg)$/i;

function sha256(content) {
  return createHash('sha256').update(content).digest('hex');
}

function fingerprint(sources) {
  return sha256(
    sources
      .map((source) => `${source.path}\0${source.sha256}\n`)
      .sort()
      .join('')
  );
}

function git(args, encoding = 'utf8') {
  const result = spawnSync('git', args, {
    cwd: root,
    encoding,
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout: 15_000,
    maxBuffer: 16 * 1024 * 1024,
  });
  if (result.error || result.status !== 0) return null;
  return result.stdout;
}

function gitNulPaths(args) {
  const result = git(args, null);
  if (result === null) return null;
  return result.toString('utf8').split('\0').filter(Boolean);
}

function isV3ProductSourcePath(sourcePath) {
  if (sourcePath.startsWith('src/')) {
    return rendererSourceExtensionPattern.test(sourcePath) && !testPathPattern.test(sourcePath);
  }
  if (sourcePath.startsWith('src-tauri/src/')) {
    return (
      sourcePath.endsWith('.rs') &&
      !testPathPattern.test(sourcePath) &&
      !/_tests\.rs$/i.test(sourcePath)
    );
  }
  return false;
}

function currentProductSourcePaths(directory) {
  return fs
    .readdirSync(path.join(root, directory), { withFileTypes: true })
    .flatMap((entry) => {
      const sourcePath = `${directory}/${entry.name}`;
      if (entry.isDirectory()) return currentProductSourcePaths(sourcePath);
      return entry.isFile() && isV3ProductSourcePath(sourcePath) ? [sourcePath] : [];
    })
    .sort();
}

function expectedDifferences(taggedFiles, workingFiles) {
  const tagged = new Map(taggedFiles.map((source) => [source.path, source.sha256]));
  const working = new Map(workingFiles.map((source) => [source.path, source.sha256]));
  return [...new Set([...tagged.keys(), ...working.keys()])].sort().flatMap((sourcePath) => {
    const taggedSha256 = tagged.get(sourcePath) ?? null;
    const workingSha256 = working.get(sourcePath) ?? null;
    if (taggedSha256 === workingSha256) return [];
    return [
      {
        path: sourcePath,
        status: taggedSha256 === null ? 'added' : workingSha256 === null ? 'removed' : 'modified',
        taggedSha256,
        workingSha256,
      },
    ];
  });
}

assert.equal(artifact.schemaVersion, 1, 'artifact schemaVersion must be 1');
assert.equal(artifact.tool, 'scripts/check-v3-parity.mjs');
assert.match(artifact.reference.mixedWorkingTreeFingerprintSha256, /^[0-9a-f]{64}$/);
assert.match(artifact.reference.v3TaggedSource.commit, /^[0-9a-f]{40}$/);
assert.match(artifact.reference.v3TaggedSource.tree, /^[0-9a-f]{40}$/);
assert.match(artifact.reference.v3TaggedSource.sourceFingerprintSha256, /^[0-9a-f]{64}$/);
assert.equal(artifact.reference.v3TaggedSource.tag, 'v3.1.0');
assert.equal(artifact.reference.v3TaggedSource.packageVersion, '3.1.0');
assert.match(artifact.reference.v3WorkingSource.sourceFingerprintSha256, /^[0-9a-f]{64}$/);
assert.match(artifact.reference.v4HeadAndWorkingSource.headCommit, /^[0-9a-f]{40}$/);
assert.match(artifact.reference.v4HeadAndWorkingSource.headTree, /^[0-9a-f]{40}$/);
assert.match(artifact.reference.v4HeadAndWorkingSource.sourceFingerprintSha256, /^[0-9a-f]{64}$/);

const tagCommit = String(
  git(['rev-parse', `${artifact.reference.v3TaggedSource.tag}^{commit}`]) ?? ''
).trim();
const tagTree = String(
  git(['rev-parse', `${artifact.reference.v3TaggedSource.tag}^{tree}`]) ?? ''
).trim();
const headCommit = String(git(['rev-parse', 'HEAD']) ?? '').trim();
const headTree = String(git(['rev-parse', 'HEAD^{tree}']) ?? '').trim();
assert.equal(tagCommit, artifact.reference.v3TaggedSource.commit, 'v3 tag commit drifted');
assert.equal(tagTree, artifact.reference.v3TaggedSource.tree, 'v3 tag tree drifted');
assert.equal(
  headCommit,
  artifact.reference.v4HeadAndWorkingSource.headCommit,
  'v4 HEAD changed after generation'
);
assert.equal(
  headTree,
  artifact.reference.v4HeadAndWorkingSource.headTree,
  'v4 HEAD tree changed after generation'
);
assert.deepEqual(
  artifact.candidateIdentity,
  collectCandidateIdentity(root, headCommit, headTree),
  'candidate source fingerprint changed after inventory generation'
);
const packageAtTag = git(['show', `${artifact.reference.v3TaggedSource.tag}:package.json`]);
assert.ok(packageAtTag, 'v3 tag package.json must be readable');
assert.equal(
  JSON.parse(packageAtTag).version,
  artifact.reference.v3TaggedSource.packageVersion,
  'v3 tag version does not match its package manifest'
);

const sourcePaths = new Set();
const sourcesByPath = new Map();
for (const source of artifact.sources) {
  assert.ok(
    source.path && !path.isAbsolute(source.path),
    'source paths must be repository-relative'
  );
  assert.match(source.sha256, /^[0-9a-f]{64}$/, `${source.path} must have a SHA-256`);
  assert.ok(
    Number.isInteger(source.lines) && source.lines > 0,
    `${source.path} must have a line count`
  );
  assert.ok(!sourcePaths.has(source.path), `${source.path} must occur once in the source manifest`);
  sourcePaths.add(source.path);
  sourcesByPath.set(source.path, source);
  const content = fs.readFileSync(path.join(root, source.path));
  assert.equal(sha256(content), source.sha256, `${source.path} changed after inventory generation`);
}
assert.equal(
  fingerprint(artifact.sources),
  artifact.reference.mixedWorkingTreeFingerprintSha256,
  'mixed working-tree fingerprint is inconsistent'
);

const taggedPaths = new Set();
for (const source of artifact.reference.v3TaggedSource.sourceFiles) {
  assert.ok(!taggedPaths.has(source.path), `${source.path} occurs twice in the v3 tag manifest`);
  taggedPaths.add(source.path);
  assert.match(source.sha256, /^[0-9a-f]{64}$/);
  const content = git(['show', `${artifact.reference.v3TaggedSource.tag}:${source.path}`], null);
  assert.ok(content, `${source.path} is absent from the v3 tag`);
  assert.equal(sha256(content), source.sha256, `${source.path} does not match the v3 tag blob`);
}
assert.equal(
  fingerprint(artifact.reference.v3TaggedSource.sourceFiles),
  artifact.reference.v3TaggedSource.sourceFingerprintSha256,
  'tagged v3 source fingerprint is inconsistent'
);
const taggedTreePaths = gitNulPaths([
  'ls-tree',
  '-r',
  '--name-only',
  '-z',
  artifact.reference.v3TaggedSource.tag,
  '--',
  'src',
  'src-tauri/src',
]);
assert.ok(taggedTreePaths, 'Git must enumerate tagged v3 source paths');
assert.deepEqual(
  [...taggedPaths].sort(),
  taggedTreePaths.filter(isV3ProductSourcePath).sort(),
  'tagged source manifest must include the complete product-source scope'
);

for (const source of artifact.reference.v3WorkingSource.sourceFiles) {
  assert.equal(
    sourcesByPath.get(source.path)?.sha256,
    source.sha256,
    `${source.path} v3 working hash is not in the source manifest`
  );
}
assert.equal(
  fingerprint(artifact.reference.v3WorkingSource.sourceFiles),
  artifact.reference.v3WorkingSource.sourceFingerprintSha256,
  'working v3 source fingerprint is inconsistent'
);
const currentTreePaths = [
  ...currentProductSourcePaths('src'),
  ...currentProductSourcePaths('src-tauri/src'),
].sort();
assert.deepEqual(
  artifact.reference.v3WorkingSource.sourceFiles.map((source) => source.path).sort(),
  currentTreePaths,
  'working v3 source manifest must include the complete product-source scope'
);
const computedSourceDifferences = expectedDifferences(
  artifact.reference.v3TaggedSource.sourceFiles,
  artifact.reference.v3WorkingSource.sourceFiles
);
assert.deepEqual(artifact.reference.v3WorkingSource.differences, computedSourceDifferences);
assert.equal(artifact.reference.v3WorkingSource.differenceCount, computedSourceDifferences.length);
assert.equal(
  artifact.reference.v3WorkingSource.matchesTaggedSource,
  computedSourceDifferences.length === 0
);
const gitTrackedChangedSourcePaths = gitNulPaths([
  'diff',
  '--no-renames',
  '--name-only',
  '-z',
  artifact.reference.v3TaggedSource.tag,
  '--',
  'src',
  'src-tauri/src',
]);
const gitUntrackedSourcePaths = gitNulPaths([
  'ls-files',
  '--others',
  '--exclude-standard',
  '-z',
  '--',
  'src',
  'src-tauri/src',
]);
assert.ok(gitTrackedChangedSourcePaths, 'Git must enumerate tracked source differences');
assert.ok(gitUntrackedSourcePaths, 'Git must enumerate untracked product sources');
const expectedGitDifferencePaths = [
  ...new Set([
    ...gitTrackedChangedSourcePaths.filter(isV3ProductSourcePath),
    ...gitUntrackedSourcePaths.filter(isV3ProductSourcePath),
  ]),
].sort();
const computedDifferencePaths = computedSourceDifferences.map((source) => source.path).sort();
assert.deepEqual(
  computedDifferencePaths,
  expectedGitDifferencePaths,
  'hash comparison must agree with independent Git tracked and untracked source evidence'
);
assert.deepEqual(
  artifact.reference.v3WorkingSource.gitDiffEvidence.trackedChangedProductSources,
  gitTrackedChangedSourcePaths.filter(isV3ProductSourcePath).sort()
);
assert.deepEqual(
  artifact.reference.v3WorkingSource.gitDiffEvidence.untrackedProductSources,
  gitUntrackedSourcePaths.filter(isV3ProductSourcePath).sort()
);
assert.deepEqual(
  artifact.reference.v3WorkingSource.gitDiffEvidence.combinedProductSourceDifferencePaths,
  expectedGitDifferencePaths
);
assert.deepEqual(
  artifact.reference.v3WorkingSource.gitDiffEvidence.hashDifferencePaths,
  computedDifferencePaths
);
assert.equal(artifact.reference.v3WorkingSource.gitDiffEvidence.agreesWithHashComparison, true);

for (const source of artifact.reference.v4HeadAndWorkingSource.sourceFiles) {
  assert.equal(
    sourcesByPath.get(source.path)?.sha256,
    source.sha256,
    `${source.path} v4 working hash is not in the source manifest`
  );
}
assert.equal(
  fingerprint(artifact.reference.v4HeadAndWorkingSource.sourceFiles),
  artifact.reference.v4HeadAndWorkingSource.sourceFingerprintSha256,
  'v4 working source fingerprint is inconsistent'
);

assert.ok(artifact.renderer.modules.length > 0, 'renderer module category must be parsed');
for (const module of artifact.renderer.modules) {
  assert.match(module.path, /^src\//);
  assert.ok(!/(^|\/)(__tests__|tests)(\/|$)|\.(test|spec)\./i.test(module.path));
  assert.ok(sourcePaths.has(module.path), `${module.path} must be fingerprinted`);
  assert.ok(Number.isInteger(module.lines) && module.lines > 0);
}

const v3ShortcutIds = artifact.shortcuts.v3.definitions.map((entry) => entry.id);
const v4SettingIds = artifact.shortcuts.v4.settingIdDispatch.map((entry) => entry.id);
for (const id of ['toggle-sidebar', 'zoom-in', 'zoom-out', 'zoom-reset']) {
  assert.ok(v4SettingIds.includes(id), `${id} must be inventoried as a v4 shortcut dispatch`);
}
const expectedMissingShortcuts = v3ShortcutIds.filter((id) => !v4SettingIds.includes(id));
const expectedV4OnlyShortcuts = v4SettingIds.filter((id) => !v3ShortcutIds.includes(id));
assert.equal(artifact.shortcuts.v3.declaredCount, v3ShortcutIds.length);
assert.equal(new Set(v3ShortcutIds).size, v3ShortcutIds.length, 'v3 shortcut ids must be unique');
assert.deepEqual(artifact.shortcuts.coverage.missingInV4, expectedMissingShortcuts);
assert.deepEqual(artifact.shortcuts.coverage.onlyInV4, expectedV4OnlyShortcuts);
assert.equal(artifact.shortcuts.coverage.v3DeclaredCount, v3ShortcutIds.length);
assert.equal(artifact.shortcuts.coverage.v4DispatchedCount, v4SettingIds.length);
assert.equal(
  artifact.shortcuts.coverage.matchedCount,
  v3ShortcutIds.length - expectedMissingShortcuts.length
);
assert.deepEqual(
  artifact.shortcuts.coverage.entries,
  v3ShortcutIds.map((id) => ({ id, v4SettingIdDispatched: v4SettingIds.includes(id) }))
);

const controlTags = new Set(['a', 'button', 'details', 'input', 'select', 'summary', 'textarea']);
assert.ok(artifact.ui.controls.length > 0, 'v3 interactive control category must be parsed');
for (const control of artifact.ui.controls) {
  assert.ok(
    controlTags.has(control.tag),
    `${control.tag} is outside the interactive control allowlist`
  );
  assert.ok(control.id, 'every inventoried control must have an id');
  assert.ok(Number.isInteger(control.source.line) && control.source.line > 0);
  assert.equal(control.source.path, 'src/index.html');
}
const relevantControls = artifact.ui.controls
  .filter((control) => ['settings', 'toolbar', 'utility', 'dialog'].includes(control.context))
  .map((control) => ({
    id: control.id,
    tag: control.tag,
    context: control.context,
    source: control.source,
  }));
const v4Keys = new Set(artifact.ui.v4KeyIdentifiers.map((entry) => entry.value));
for (const id of [
  'sidebar-toggle',
  'zoom-popup',
  'zoom-out-btn',
  'zoom-in-btn',
  'zoom-level-display',
  'zoom-reset-btn',
]) {
  assert.ok(v4Keys.has(id), `${id} must be inventoried as a v4 shell control key`);
}
const expectedControlMatches = relevantControls.filter((control) => v4Keys.has(control.id));
const expectedControlMismatches = relevantControls.filter((control) => !v4Keys.has(control.id));
assert.deepEqual(artifact.ui.exactV4IdentifierMatches, expectedControlMatches);
assert.deepEqual(artifact.ui.noExactV4IdentifierMatch, expectedControlMismatches);
assert.deepEqual(
  artifact.ui.utilityNoExactV4IdentifierMatch,
  expectedControlMismatches.filter((control) => control.context === 'utility')
);
for (const context of ['settings', 'toolbar', 'utility', 'dialog']) {
  assert.equal(
    artifact.ui.contextCounts[context],
    artifact.ui.controls.filter((control) => control.context === context).length,
    `${context} control count is inconsistent`
  );
}
assert.equal(
  artifact.ui.behaviorVerified,
  false,
  'static inventory must not claim UI behavior proof'
);

const actionOccurrences = artifact.ui.dataActionInventory.occurrences;
assert.ok(actionOccurrences.length > 0, 'data-action source declarations must be inventoried');
const taggedMarkupSources = new Map();
function taggedMarkupBlock(occurrence) {
  let source = taggedMarkupSources.get(occurrence.source.path);
  if (!source) {
    const bytes = git(
      ['show', `${artifact.reference.v3TaggedSource.tag}:${occurrence.source.path}`],
      null
    );
    assert.ok(bytes, `${occurrence.source.path} must exist in tagged v3 source`);
    source = bytes.toString('utf8').split(/\r?\n/);
    taggedMarkupSources.set(occurrence.source.path, source);
  }
  const startLineIndex = occurrence.source.line - 1;
  const startColumnIndex = (occurrence.source.column ?? 1) - 1;
  return [
    source[startLineIndex]?.slice(startColumnIndex) ?? '',
    ...source.slice(startLineIndex + 1),
  ]
    .join('\n')
    .split('>', 1)[0];
}
for (const occurrence of actionOccurrences) {
  assert.ok(occurrence.value, 'static data-action values must be present');
  assert.ok(Number.isInteger(occurrence.source.line) && occurrence.source.line > 0);
  assert.ok(
    sourcePaths.has(occurrence.source.path),
    `${occurrence.source.path} must be fingerprinted`
  );
}
for (const occurrence of actionOccurrences.filter((entry) => entry.syntax === 'markup-attribute')) {
  assert.ok(
    Number.isInteger(occurrence.source.column) && occurrence.source.column > 0,
    'markup action references must include their source column'
  );
  const markupBlock = taggedMarkupBlock(occurrence);
  const valuePattern = occurrence.value.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
  assert.match(
    markupBlock,
    new RegExp(`data-action\\s*=\\s*(["'])${valuePattern}\\1`),
    `literal data-action ${occurrence.value} must match its tagged markup source`
  );
}
for (const occurrence of artifact.ui.dataActionInventory.dynamicOccurrences) {
  assert.ok(occurrence.expression, 'dynamic data-action entries must retain their expression');
  if (occurrence.syntax === 'markup-attribute') {
    assert.match(
      occurrence.expression,
      /\$\{[^}]+\}/,
      'only templated markup attribute expressions may be classified as dynamic'
    );
    assert.ok(
      taggedMarkupBlock(occurrence).includes(occurrence.expression),
      'dynamic markup expression must match its tagged source attribute'
    );
  }
}
const taggedIndexHtml = git(
  ['show', `${artifact.reference.v3TaggedSource.tag}:src/index.html`],
  null
);
assert.ok(taggedIndexHtml, 'tagged v3 index.html must be readable');
for (const literalAction of ['open', 'copy', 'delete', 'duplicate']) {
  const literalMarkupPattern = new RegExp(`data-action\\s*=\\s*(["'])${literalAction}\\1`);
  assert.match(
    taggedIndexHtml.toString('utf8'),
    literalMarkupPattern,
    `tagged v3 HTML must contain literal ${literalAction} action markup`
  );
  const literalOccurrences = actionOccurrences.filter(
    (entry) =>
      entry.value === literalAction &&
      entry.syntax === 'markup-attribute' &&
      entry.source.path === 'src/index.html'
  );
  assert.ok(
    literalOccurrences.length > 0,
    `literal ${literalAction} must be inventoried as markup`
  );
  for (const occurrence of literalOccurrences) {
    assert.match(
      taggedMarkupBlock(occurrence),
      literalMarkupPattern,
      `tagged v3 markup starting at line ${occurrence.source.line} must contain literal ${literalAction}`
    );
  }
  assert.ok(
    !artifact.ui.dataActionInventory.dynamicOccurrences.some(
      (entry) => entry.source.path === 'src/index.html' && entry.expression === literalAction
    ),
    `literal ${literalAction} must not be classified as dynamic`
  );
}
assert.deepEqual(
  artifact.ui.dataActionInventory.contextCommands.occurrences,
  actionOccurrences.filter((entry) => entry.context === 'context-menu')
);
const actionGroups = new Map();
for (const occurrence of actionOccurrences) {
  const group = actionGroups.get(occurrence.value) ?? [];
  group.push(occurrence);
  actionGroups.set(occurrence.value, group);
}
const expectedActionDuplicates = [...actionGroups.entries()]
  .filter(([, occurrences]) => occurrences.length > 1)
  .sort(([left], [right]) => left.localeCompare(right))
  .map(([value, occurrences]) => ({ value, occurrenceCount: occurrences.length, occurrences }));
assert.deepEqual(artifact.ui.dataActionInventory.duplicateValues, expectedActionDuplicates);
assert.ok(
  artifact.ui.semanticElements.occurrences.length > 0,
  'explicit v3 role-bearing elements must be inventoried'
);
for (const element of artifact.ui.semanticElements.occurrences) {
  assert.ok(element.role);
  assert.ok(Number.isInteger(element.source.line) && element.source.line > 0);
}

const v3PaletteIds = artifact.ui.commandPalette.v3Ids.map((entry) => entry.id);
const paletteInventory = artifact.ui.commandPalette;
const v4PaletteIds = paletteInventory.v4CandidateIds;
const expectedPaletteCounterparts = [
  {
    v3Id: 'toggle-preview',
    v4Id: 'toggle-preview-panel',
    reason: 'The preview toggle has a renamed v4 setting-id; this maps identifiers only.',
  },
];
const v4SettingPaletteDefinitions = artifact.shortcuts.v4.settingIdDispatch
  .filter((entry) => entry.id !== 'command-palette')
  .map((entry) => ({ ...entry, kind: 'setting-id-dispatch' }));
const explicitPaletteDefinitions = paletteInventory.v4ExplicitDescriptors.map((entry) => ({
  ...entry,
  kind: 'literal-palette-descriptor',
}));
const expectedPaletteDefinitions = [...v4SettingPaletteDefinitions, ...explicitPaletteDefinitions];
const expectedPaletteCandidateIds = [
  ...new Set(expectedPaletteDefinitions.map((entry) => entry.id)),
];
const expectedPaletteCandidateSet = new Set(expectedPaletteCandidateIds);
const expectedPaletteV3Set = new Set(v3PaletteIds);
const counterpartByV3Id = new Map(
  expectedPaletteCounterparts.map((counterpart) => [counterpart.v3Id, counterpart])
);
const expectedPaletteEntries = v3PaletteIds.map((id) => {
  const knownV4Counterpart = counterpartByV3Id.get(id) ?? null;
  const exactV4PaletteIdCandidate = expectedPaletteCandidateSet.has(id);
  const mappedCandidate =
    knownV4Counterpart !== null && expectedPaletteCandidateSet.has(knownV4Counterpart.v4Id);
  return {
    id,
    exactV4PaletteIdCandidate,
    knownV4Counterpart,
    coveredByV4PaletteIdCandidate: exactV4PaletteIdCandidate || mappedCandidate,
  };
});
const expectedMissingPaletteIds = expectedPaletteEntries
  .filter((entry) => !entry.coveredByV4PaletteIdCandidate)
  .map((entry) => entry.id);
const expectedMappedPaletteIds = expectedPaletteEntries.filter(
  (entry) => !entry.exactV4PaletteIdCandidate && entry.coveredByV4PaletteIdCandidate
);
const expectedV4OnlyPaletteIds = expectedPaletteCandidateIds.filter(
  (id) =>
    !expectedPaletteV3Set.has(id) && !expectedPaletteCounterparts.some((entry) => entry.v4Id === id)
);
assert.equal(artifact.ui.commandPalette.v3ParseStatus, 'parsed');
assert.equal(paletteInventory.v4ExplicitDescriptorParseStatus, 'parsed');
const expectedPaletteDescriptorContracts = [
  {
    id: 'refresh',
    labelExpression: '"Refresh"',
    description: 'Reload current folder',
    keywords: ['reload', 'rescan'],
    actionVariant: 'Refresh',
    selectionGuarded: false,
  },
  {
    id: 'find-duplicates',
    labelExpression: '"Find Duplicates"',
    description: 'Scan current folder for duplicate files',
    keywords: ['dupes', 'dedupe', 'integrity'],
    actionVariant: 'FindDuplicates',
    selectionGuarded: false,
  },
  {
    id: 'rename',
    labelExpression: '"Rename"',
    description: 'Rename selected item',
    keywords: ['edit name'],
    actionVariant: 'Rename',
    selectionGuarded: false,
  },
  {
    id: 'grid-view',
    labelExpression: '"Grid View"',
    description: 'Switch to grid view',
    keywords: ['tiles'],
    actionVariant: 'GridView',
    selectionGuarded: false,
  },
  {
    id: 'list-view',
    labelExpression: '"List View"',
    description: 'Switch to list view',
    keywords: ['rows', 'details'],
    actionVariant: 'ListView',
    selectionGuarded: false,
  },
  {
    id: 'column-view',
    labelExpression: '"Column View"',
    description: 'Browse folders in columns',
    keywords: ['columns', 'finder'],
    actionVariant: 'ColumnView',
    selectionGuarded: false,
  },
  {
    id: 'delete',
    labelExpression: 'trash_action_label()',
    description: 'Move selected items to the system trash',
    keywords: ['delete', 'trash', 'remove'],
    actionVariant: 'TrashSelection',
    selectionGuarded: true,
  },
  {
    id: 'delete-permanently',
    labelExpression: '"Delete Permanently"',
    description: 'Permanently delete selected items',
    keywords: ['delete', 'permanent', 'remove forever'],
    actionVariant: 'PermanentDelete',
    selectionGuarded: true,
  },
];
assert.deepEqual(
  paletteInventory.v4ExplicitDescriptors.map(
    ({ id, labelExpression, description, keywords, actionVariant, selectionGuarded }) => ({
      id,
      labelExpression,
      description,
      keywords,
      actionVariant,
      selectionGuarded,
    })
  ),
  expectedPaletteDescriptorContracts,
  'the six original palette descriptors and both delete commands must remain explicit and wired'
);
assert.ok(sourcePaths.has(paletteInventory.v4CandidateSources.orderedSettingIdDispatch.path));
assert.ok(sourcePaths.has(paletteInventory.v4CandidateSources.literalPaletteDescriptors.path));
assert.ok(sourcePaths.has(paletteInventory.v4CandidateSources.paletteCommandFunction.path));
assert.ok(sourcePaths.has(paletteInventory.v4CandidateSources.trashActionLabel.path));
for (const source of [
  paletteInventory.v4CandidateSources.paletteCommandFunction,
  paletteInventory.v4CandidateSources.trashActionLabel,
]) {
  assert.equal(source.path, 'crates/iyeris-app/src/shell_shortcuts.rs');
  assert.ok(Number.isInteger(source.lineStart) && source.lineStart > 0);
  assert.ok(Number.isInteger(source.lineEnd) && source.lineEnd >= source.lineStart);
}
assert.deepEqual(paletteInventory.v4PaletteCommandFunction, {
  status: 'parsed',
  stateAware: true,
  selectionGuard: true,
  guardedDeleteIds: ['delete', 'delete-permanently'],
  source: paletteInventory.v4CandidateSources.paletteCommandFunction,
});
assert.deepEqual(paletteInventory.v4TrashActionLabel, {
  status: 'parsed',
  windowsLabel: 'Move to Recycle Bin',
  otherLabel: 'Move to Trash',
  source: paletteInventory.v4CandidateSources.trashActionLabel,
});
const paletteSource = fs.readFileSync(
  path.join(root, paletteInventory.v4CandidateSources.paletteCommandFunction.path),
  'utf8'
);
assert.match(
  paletteSource,
  /pub\(crate\)\s+fn\s+palette_commands\s*\(\s*state\s*:\s*&BrowserState\s*\)/,
  'palette inventory must reflect the state-aware command function'
);
assert.match(
  paletteSource,
  /if\s+!state\.active_pane_selection\(\)\.is_empty\(\)\s*\{\s*commands\.extend\(\[\s*PaletteCommand\s*\{\s*id\s*:\s*"delete"[\s\S]*?PaletteCommand\s*\{\s*id\s*:\s*"delete-permanently"[\s\S]*?\]\);/,
  'both delete commands must be inside the active-pane selection guard'
);
assert.match(
  paletteSource,
  /id\s*:\s*"delete"\s*,\s*label\s*:\s*trash_action_label\(\)\s*,[\s\S]*?action\s*:\s*PaletteCommandAction::TrashSelection/,
  'the canonical delete palette command must reference the dynamic Trash/Recycle Bin label and Trash action'
);
assert.match(
  paletteSource,
  /id\s*:\s*"delete-permanently"\s*,\s*label\s*:\s*"Delete Permanently"\s*,[\s\S]*?action\s*:\s*PaletteCommandAction::PermanentDelete/,
  'the permanent-delete palette command must reference its explicit permanent action'
);
const trashActionLabelSource = fs.readFileSync(
  path.join(root, paletteInventory.v4CandidateSources.trashActionLabel.path),
  'utf8'
);
assert.match(trashActionLabelSource, /cfg!\s*\(\s*target_os\s*=\s*"windows"\s*\)/);
assert.match(trashActionLabelSource, /"Move to Recycle Bin"/);
assert.match(trashActionLabelSource, /"Move to Trash"/);
assert.match(
  trashActionLabelSource,
  /if\s+cfg!\s*\(\s*target_os\s*=\s*"windows"\s*\)\s*\{\s*"Move to Recycle Bin"\s*\}\s*else\s*\{\s*"Move to Trash"\s*\}/,
  'Recycle Bin wording must be Windows-specific and Trash wording must be the other-platform branch'
);
for (const descriptor of paletteInventory.v4ExplicitDescriptors) {
  assert.equal(
    descriptor.source.path,
    paletteInventory.v4CandidateSources.literalPaletteDescriptors.path
  );
  assert.ok(Number.isInteger(descriptor.source.lineStart) && descriptor.source.lineStart > 0);
  const sourceLines = paletteSource.split(/\r?\n/);
  const descriptorSource = sourceLines
    .slice(descriptor.source.lineStart - 1, descriptor.source.lineEnd)
    .join('\n');
  assert.match(
    descriptorSource,
    new RegExp(`id\\s*:\\s*"${descriptor.id.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}"`),
    `${descriptor.id} source reference must point at its descriptor`
  );
  assert.ok(descriptorSource.includes(descriptor.labelExpression));
  assert.ok(descriptorSource.includes(`PaletteCommandAction::${descriptor.actionVariant}`));
  assert.equal(
    descriptor.selectionGuarded,
    descriptor.id === 'delete' || descriptor.id === 'delete-permanently'
  );
  for (const keyword of descriptor.keywords) assert.ok(descriptorSource.includes(`"${keyword}"`));
}
assert.deepEqual(paletteInventory.knownIdCounterparts, expectedPaletteCounterparts);
assert.deepEqual(paletteInventory.v4CandidateDefinitions, expectedPaletteDefinitions);
assert.deepEqual(v4PaletteIds, expectedPaletteCandidateIds);
assert.equal(paletteInventory.configuredActionsTested, false);
assert.equal(paletteInventory.coverage.v3DeclaredCount, v3PaletteIds.length);
assert.equal(paletteInventory.coverage.v4CandidateCount, v4PaletteIds.length);
assert.equal(
  paletteInventory.coverage.exactMatchCount,
  expectedPaletteEntries.filter((entry) => entry.exactV4PaletteIdCandidate).length
);
assert.equal(paletteInventory.coverage.knownMappedCount, expectedMappedPaletteIds.length);
assert.equal(
  paletteInventory.coverage.coveredCount,
  expectedPaletteEntries.filter((entry) => entry.coveredByV4PaletteIdCandidate).length
);
assert.deepEqual(paletteInventory.coverage.missingInV4, expectedMissingPaletteIds);
assert.deepEqual(paletteInventory.coverage.onlyInV4, expectedV4OnlyPaletteIds);
assert.deepEqual(paletteInventory.coverage.entries, expectedPaletteEntries);
assert.deepEqual(
  paletteInventory.coverage.mappedIds,
  expectedMappedPaletteIds.map((entry) => ({
    v3Id: entry.id,
    v4Id: entry.knownV4Counterpart.v4Id,
    reason: entry.knownV4Counterpart.reason,
    v3Source: paletteInventory.v3Ids.find((candidate) => candidate.id === entry.id)?.source,
    v4Source: expectedPaletteDefinitions.find(
      (candidate) => candidate.id === entry.knownV4Counterpart.v4Id
    )?.source,
  }))
);

assert.ok(
  artifact.native.v3.registrations.length > 0,
  'v3 native invoke registrations must be parsed'
);
assert.ok(
  artifact.native.v3.rendererInvocations.length > 0,
  'renderer invoke references must be parsed'
);
assert.equal(
  artifact.native.v3.registrationCoverage.registeredCount,
  artifact.native.v3.registrations.length
);
assert.equal(
  artifact.native.v3.registrationCoverage.literalRendererInvocationCount,
  artifact.native.v3.rendererInvocations.length
);
assert.equal(
  artifact.native.v3.registrationCoverage.literalCommandsMissingRegistration.length,
  new Set(artifact.native.v3.unregisteredLiteralInvocations.map((entry) => entry.command)).size
);

const expectedGapIds = [];
if (expectedMissingShortcuts.length > 0)
  expectedGapIds.push('v3-shortcut-ids-without-v4-setting-id-dispatch');
if (expectedMissingPaletteIds.length > 0)
  expectedGapIds.push('v3-command-palette-ids-without-v4-palette-candidate');
if (expectedControlMismatches.length > 0)
  expectedGapIds.push('v3-controls-without-exact-v4-key-identifier');
if (expectedControlMismatches.some((control) => control.context === 'utility')) {
  expectedGapIds.push('v3-utility-controls-without-exact-v4-key-identifier');
}
if (artifact.ui.v3SettingsMappings.some((entry) => !entry.presentInV4SettingsModel)) {
  expectedGapIds.push('v3-setting-fields-missing-from-v4-settings-model');
}
if (artifact.native.v3.registrationCoverage.literalCommandsMissingRegistration.length > 0) {
  expectedGapIds.push('v3-renderer-invocations-without-parsed-registration');
}
assert.deepEqual(
  artifact.gaps.map((gap) => gap.id),
  expectedGapIds,
  'gap groups must match computed source differences'
);
assert.equal(artifact.completeness.gapGroups, artifact.gaps.length);
assert.equal(artifact.completeness.staticInventoryProvesBehavior, false);
assert.ok(artifact.completeness.unverifiedAreas.length > 0);
assert.ok(artifact.completeness.unverifiedAreas.includes('UI behavior and control reachability'));
assert.equal(artifact.completeness.complete, false);
assert.equal(artifact.completeness.status, 'incomplete');

const ledger = JSON.parse(
  fs.readFileSync(path.join(root, 'docs', 'V3-PARITY-LEDGER.json'), 'utf8')
);
const ledgerEvaluation = evaluateLedger({
  root,
  artifact,
  ledger,
  evidence: loadEvidence(root),
  candidateIdentity: artifact.candidateIdentity,
});
assert.deepEqual(
  artifact.parityLedger,
  ledgerEvaluation,
  'stored parity ledger evaluation changed after inventory generation'
);
assert.equal(ledgerEvaluation.ledgerErrors.length, 0, 'parity ledger structure is malformed');

process.stdout.write(
  `Artifact accepted: ${artifactPath} (${v3ShortcutIds.length} v3 shortcuts, ${artifact.ui.controls.length} identified controls, ${artifact.ui.dataActionInventory.contextCommands.occurrences.length} context-command declarations, ${artifact.gaps.length} computed gap groups; ${ledgerEvaluation.completeWorkflowCount}/${ledgerEvaluation.workflowCount} workflows complete; ${ledgerEvaluation.evidence.validRecords}/${ledgerEvaluation.evidence.records} evidence records accepted; status ${artifact.completeness.status})\n`
);
if (ledgerEvaluation.evidence.rejectedRecords.length > 0) {
  process.stdout.write(
    `Rejected evidence records: ${ledgerEvaluation.evidence.rejectedRecords.length} (stale, skipped, malformed, wrong-host, or non-allowlisted evidence does not count).\n`
  );
}
