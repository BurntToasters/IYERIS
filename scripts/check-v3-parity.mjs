import { spawnSync } from 'node:child_process';
import { createHash, randomUUID } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import {
  collectCandidateIdentity,
  evidenceArchivePath,
  evidencePath,
  evidenceRunners,
  evaluateLedger,
  extractRunnerScenarios,
  loadEvidence,
  normalizeHost,
  sha256,
} from './check-v3-parity-ledger.mjs';
import { classifyDynamicInputs } from './v3-dynamic-inputs.mjs';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..');
const artifactPath = path.join(root, 'target', 'e2e', 'v3-parity.json');
const captureOptions = new Map([
  ['--capture-v3-reference', 'v3-reference'],
  ['--capture-v4-headless', 'v4-headless'],
  ['--capture-v4-core', 'v4-core'],
]);
const acceptedOptions = new Set(['--require-complete', ...captureOptions.keys()]);
const unknownOptions = process.argv.slice(2).filter((option) => !acceptedOptions.has(option));
const requireCompleteCount = process.argv
  .slice(2)
  .filter((option) => option === '--require-complete').length;
const repeatedCaptureOptions = [...captureOptions.keys()].filter(
  (option) => process.argv.slice(2).filter((argument) => argument === option).length > 1
);
if (unknownOptions.length > 0 || requireCompleteCount > 1 || repeatedCaptureOptions.length > 0) {
  process.stderr.write(
    'Usage: node scripts/check-v3-parity.mjs [--require-complete] [--capture-v3-reference] [--capture-v4-headless] [--capture-v4-core]\n'
  );
  process.exit(2);
}
const requireComplete = process.argv.includes('--require-complete');
const requestedCaptures = process.argv
  .slice(2)
  .map((option) => captureOptions.get(option))
  .filter(Boolean);

const testPathPattern = /(^|\/)(__tests__|tests)(\/|$)|\.(test|spec)\./i;
const codeExtensionPattern = /\.(?:[cm]?[jt]sx?)$/i;
const rendererSourceExtensionPattern = /\.(?:[cm]?[jt]sx?|css|html|json|svg)$/i;
// The headless runner currently exercises about 275 browser cases. Each app launch has a
// 120-second case timeout, so the one-launch-per-case ceiling is about 9.2 hours. Allow bounded
// room for build/startup and restart cases; the per-case timeouts in check-app-headless remain
// the effective limit for any individual app run.
const V4_HEADLESS_WHOLE_SUITE_TIMEOUT_MS = 12 * 60 * 60 * 1000;
const interactiveTags = new Set([
  'a',
  'button',
  'details',
  'input',
  'select',
  'summary',
  'textarea',
]);
const v3Tag = 'v3.1.0';
const voidTags = new Set([
  'area',
  'base',
  'br',
  'col',
  'embed',
  'hr',
  'img',
  'input',
  'link',
  'meta',
  'param',
  'source',
  'track',
  'wbr',
]);
const outputSources = new Map();

function hash(content) {
  return createHash('sha256').update(content).digest('hex');
}

function gitValue(args) {
  const result = spawnSync('git', args, {
    cwd: root,
    encoding: 'utf8',
    shell: false,
    stdio: 'pipe',
    windowsHide: true,
    timeout: 15_000,
    maxBuffer: 1024 * 1024,
  });
  if (result.error || result.status !== 0) return null;
  return result.stdout.trim() || null;
}

function gitBytes(args) {
  const result = spawnSync('git', args, {
    cwd: root,
    encoding: null,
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
  const result = gitBytes(args);
  if (result === null) return null;
  return result.toString('utf8').split('\0').filter(Boolean);
}

function gitTreePaths(reference, directories) {
  const result = spawnSync(
    'git',
    ['ls-tree', '-r', '--name-only', '-z', reference, '--', ...directories],
    {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'pipe',
      windowsHide: true,
      timeout: 15_000,
      maxBuffer: 16 * 1024 * 1024,
    }
  );
  if (result.error || result.status !== 0) return [];
  return result.stdout.split('\0').filter(Boolean).sort();
}

function fingerprint(records) {
  return hash(
    records
      .map((record) => `${record.path}\0${record.sha256}\n`)
      .sort()
      .join('')
  );
}

function listFiles(directory, accept) {
  const found = [];
  for (const entry of fs.readdirSync(path.join(root, directory), { withFileTypes: true })) {
    const relative = `${directory}/${entry.name}`;
    if (entry.isDirectory()) {
      found.push(...listFiles(relative, accept));
    } else if (entry.isFile() && accept(relative)) {
      found.push(relative);
    }
  }
  return found.sort();
}

function isV3ProductSourcePath(relativePath) {
  if (relativePath.startsWith('src/')) {
    return rendererSourceExtensionPattern.test(relativePath) && !testPathPattern.test(relativePath);
  }
  if (relativePath.startsWith('src-tauri/src/')) {
    return (
      relativePath.endsWith('.rs') &&
      !testPathPattern.test(relativePath) &&
      !/_tests\.rs$/i.test(relativePath)
    );
  }
  return false;
}

function lineCount(text) {
  if (text.length === 0) return 0;
  const lines = text.split(/\r?\n/);
  if (lines.at(-1) === '') lines.pop();
  return lines.length;
}

function lineNumber(text, offset) {
  let line = 1;
  for (let index = 0; index < offset; index += 1) {
    if (text.charCodeAt(index) === 10) line += 1;
  }
  return line;
}

function columnNumber(text, offset) {
  return offset - text.lastIndexOf('\n', offset - 1);
}

function addSource(relativePath) {
  if (outputSources.has(relativePath)) return outputSources.get(relativePath);
  const bytes = fs.readFileSync(path.join(root, relativePath));
  const text = bytes.toString('utf8');
  const record = {
    path: relativePath,
    sha256: hash(bytes),
    lines: lineCount(text),
  };
  outputSources.set(relativePath, record);
  return record;
}

function sourceRef(relativePath, startOffset, endOffset = startOffset) {
  const text = readText(relativePath);
  return {
    path: relativePath,
    lineStart: lineNumber(text, startOffset),
    lineEnd: lineNumber(text, Math.max(startOffset, endOffset)),
  };
}

function readText(relativePath) {
  addSource(relativePath);
  return fs.readFileSync(path.join(root, relativePath), 'utf8');
}

function camelToSnake(value) {
  return value
    .replace(/([a-z0-9])([A-Z])/g, '$1_$2')
    .replace(/([A-Z])([A-Z][a-z])/g, '$1_$2')
    .toLowerCase();
}

function camelToSnakeFieldSet(text) {
  const structStart = text.indexOf('pub struct Settings {');
  if (structStart < 0) return { fields: [], status: 'not-found' };
  const structEnd = text.indexOf('\n}', structStart);
  if (structEnd < 0) return { fields: [], status: 'unterminated' };
  const body = text.slice(structStart, structEnd);
  const fields = [...body.matchAll(/^\s*pub\s+([a-z][a-z0-9_]*)\s*:/gm)].map((match) => match[1]);
  return { fields, status: fields.length > 0 ? 'parsed' : 'empty' };
}

function parseShortcutDefinitions(relativePath) {
  const text = readText(relativePath);
  const marker = text.indexOf('export const SHORTCUT_DEFINITIONS');
  if (marker < 0)
    return { status: 'not-found', definitions: [], source: sourceRef(relativePath, 0) };
  const end = text.indexOf('\n];', marker);
  if (end < 0)
    return { status: 'unterminated', definitions: [], source: sourceRef(relativePath, marker) };
  const definitions = [];
  const body = text.slice(marker, end + 3);
  for (const match of body.matchAll(/\bid\s*:\s*(['"])([^'"]+)\1/g)) {
    const offset = marker + match.index;
    definitions.push({
      id: match[2],
      source: sourceRef(relativePath, offset, offset + match[0].length),
    });
  }
  return {
    status: definitions.length > 0 ? 'parsed' : 'empty',
    definitions,
    source: sourceRef(relativePath, marker, end + 3),
  };
}

function parseV4SettingIdDispatch(relativePath) {
  const text = readText(relativePath);
  const orderMarker = text.indexOf('const ORDERED:');
  const orderEnd = orderMarker < 0 ? -1 : text.indexOf('];', orderMarker);
  const mappingMarker = text.indexOf('fn setting_id(self)');
  const mappingEnd = mappingMarker < 0 ? -1 : text.indexOf('\n    fn label(', mappingMarker);
  if (orderMarker < 0 || orderEnd < 0 || mappingMarker < 0 || mappingEnd < 0) {
    return {
      status: 'unparsed',
      dispatch: [],
      orderedVariants: [],
      orderSource: sourceRef(relativePath, Math.max(orderMarker, 0)),
      mappingSource: sourceRef(relativePath, Math.max(mappingMarker, 0)),
    };
  }
  const orderedBody = text.slice(orderMarker, orderEnd + 2);
  const orderedVariants = [...orderedBody.matchAll(/\bSelf::([A-Z][A-Za-z0-9_]*)/g)].map(
    (match) => match[1]
  );
  const orderedSet = new Set(orderedVariants);
  const mappingBody = text.slice(mappingMarker, mappingEnd);
  const dispatch = [];
  for (const match of mappingBody.matchAll(/Self::([A-Z][A-Za-z0-9_]*)\s*=>\s*"([^"]+)"/g)) {
    if (!orderedSet.has(match[1])) continue;
    const offset = mappingMarker + match.index;
    dispatch.push({
      variant: match[1],
      id: match[2],
      source: sourceRef(relativePath, offset, offset + match[0].length),
    });
  }
  return {
    status: dispatch.length > 0 ? 'parsed' : 'empty',
    dispatch,
    orderedVariants,
    orderSource: sourceRef(relativePath, orderMarker, orderEnd + 2),
    mappingSource: sourceRef(relativePath, mappingMarker, mappingEnd),
  };
}

function parseHtmlAttributes(source) {
  const attributes = {};
  const attributePattern = /([^\s=/>]+)(?:\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+)))?/g;
  for (const match of source.matchAll(attributePattern)) {
    const name = match[1].toLowerCase();
    const value = match[2] ?? match[3] ?? match[4] ?? '';
    attributes[name] = value;
  }
  return attributes;
}

function blankHtmlComments(text) {
  return text.replace(/<!--[\s\S]*?-->/g, (comment) => comment.replace(/[^\r\n]/g, ' '));
}

function classifyContext(elements) {
  const reverse = [...elements].reverse();
  const allIds = reverse.map((element) => element.id ?? '').filter(Boolean);
  const allClasses = reverse.flatMap((element) => (element.className ?? '').split(/\s+/));
  const allRoles = reverse.map((element) => element.role ?? '');
  if (
    allIds.some((id) => id === 'settings-modal' || id === 'settings-quick-actions') ||
    allClasses.some((name) => name.startsWith('settings-'))
  ) {
    return 'settings';
  }
  if (
    allIds.some((id) => id === 'utility-drawer' || id.startsWith('utility-')) ||
    allClasses.some((name) => name.startsWith('utility-'))
  ) {
    return 'utility';
  }
  if (
    allRoles.includes('toolbar') ||
    allClasses.some(
      (name) => name === 'toolbar' || name.startsWith('toolbar-') || name.startsWith('titlebar')
    )
  ) {
    return 'toolbar';
  }
  if (
    allRoles.includes('dialog') ||
    allIds.some((id) => id.endsWith('-modal')) ||
    allClasses.some((name) => name === 'modal-overlay' || name === 'dialog-modal')
  ) {
    return 'dialog';
  }
  return 'other';
}

function parseV3Controls(relativePath) {
  const raw = readText(relativePath);
  const text = blankHtmlComments(raw);
  const stack = [];
  const controls = [];
  const unkeyedCounts = { settings: 0, toolbar: 0, utility: 0, dialog: 0, other: 0 };
  const tagPattern = /<\/?([a-z][a-z0-9:-]*)\b([^>]*)>/gi;
  for (const match of text.matchAll(tagPattern)) {
    const tag = match[1].toLowerCase();
    const rawAttributes = match[2] ?? '';
    const offset = match.index;
    const isClose = text[offset + 1] === '/';
    if (isClose) {
      for (let index = stack.length - 1; index >= 0; index -= 1) {
        if (stack[index].tag === tag) {
          stack.length = index;
          break;
        }
      }
      continue;
    }

    const attributes = parseHtmlAttributes(rawAttributes.replace(/\/\s*$/, ''));
    const element = {
      tag,
      id: attributes.id || null,
      className: attributes.class || '',
      role: attributes.role || '',
    };
    const hierarchy = [...stack, element];
    if (interactiveTags.has(tag)) {
      const context = classifyContext(hierarchy);
      if (element.id) {
        controls.push({
          tag,
          id: element.id,
          inputType: tag === 'input' ? attributes.type || 'text' : null,
          role: attributes.role || null,
          context,
          source: { path: relativePath, line: lineNumber(text, offset) },
        });
      } else {
        unkeyedCounts[context] += 1;
      }
    }
    if (!voidTags.has(tag) && !rawAttributes.trimEnd().endsWith('/')) stack.push(element);
  }
  const ids = new Set();
  const duplicateIds = [];
  for (const control of controls) {
    if (ids.has(control.id)) duplicateIds.push(control.id);
    ids.add(control.id);
  }
  return {
    status: controls.length > 0 ? 'parsed' : 'empty',
    controls,
    unkeyedCounts,
    duplicateIds: [...new Set(duplicateIds)].sort(),
  };
}

function classifyMarkupContext(elements, relativePath) {
  const reverse = [...elements].reverse();
  const ids = reverse.map((element) => element.id ?? '').filter(Boolean);
  const classes = reverse.flatMap((element) => (element.className ?? '').split(/\s+/));
  const roles = reverse.map((element) => element.role ?? '');
  if (
    ids.includes('context-menu') ||
    classes.some((name) => name === 'context-menu' || name.startsWith('context-menu-')) ||
    roles.includes('menuitem')
  ) {
    return 'context-menu';
  }
  if (relativePath.endsWith('/rendererPropertiesDialog.ts')) return 'properties-dialog';
  if (relativePath.endsWith('/rendererSidebar.ts')) return 'sidebar';
  return classifyContext(elements);
}

function parseV3MarkupInventory(relativePaths) {
  const dataActions = [];
  const dynamicDataActions = [];
  const semanticElements = [];
  const markupTagPattern = /<\/?([a-z][a-z0-9:-]*)\b([^>]*)>/gi;
  const literalDatasetWriter = /\.dataset\.action\s*=\s*(['"])([^'"]*)\1/g;
  const dynamicDatasetWriter = /\.dataset\.action\s*=\s*([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)/g;
  const literalAttributeWriter =
    /\.setAttribute\(\s*(['"])data-action\1\s*,\s*(['"])([^'"]*)\2\s*\)/g;
  const dynamicAttributeWriter = /\.setAttribute\(\s*(['"])data-action\1\s*,\s*([^,'")][^)]*)\)/g;

  for (const relativePath of relativePaths) {
    const raw = readText(relativePath);
    const text = blankHtmlComments(raw);
    const stack = [];
    for (const match of text.matchAll(markupTagPattern)) {
      const tag = match[1].toLowerCase();
      const rawAttributes = match[2] ?? '';
      const offset = match.index;
      if (text[offset + 1] === '/') {
        for (let index = stack.length - 1; index >= 0; index -= 1) {
          if (stack[index].tag === tag) {
            stack.length = index;
            break;
          }
        }
        continue;
      }
      const attributes = parseHtmlAttributes(rawAttributes.replace(/\/\s*$/, ''));
      const element = {
        tag,
        id: attributes.id || null,
        className: attributes.class || '',
        role: attributes.role || '',
      };
      const hierarchy = [...stack, element];
      const context = classifyMarkupContext(hierarchy, relativePath);
      if (attributes.role) {
        semanticElements.push({
          tag,
          id: element.id,
          role: attributes.role,
          dynamic: /\$\{[^}]+\}/.test(attributes.role),
          context,
          source: { path: relativePath, line: lineNumber(text, offset) },
        });
      }
      if (Object.hasOwn(attributes, 'data-action')) {
        const rawValue = attributes['data-action'];
        const dynamic = /\$\{[^}]+\}/.test(rawValue);
        const entry = {
          value: dynamic ? null : rawValue,
          expression: dynamic ? rawValue : null,
          tag,
          id: element.id,
          role: element.role || null,
          context,
          syntax: 'markup-attribute',
          source: {
            path: relativePath,
            line: lineNumber(text, offset),
            column: columnNumber(text, offset),
          },
        };
        (dynamic ? dynamicDataActions : dataActions).push(entry);
      }
      if (!voidTags.has(tag) && !rawAttributes.trimEnd().endsWith('/')) stack.push(element);
    }

    if (!relativePath.endsWith('.ts') && !relativePath.endsWith('.js')) continue;
    for (const match of text.matchAll(literalDatasetWriter)) {
      dataActions.push({
        value: match[2],
        expression: null,
        tag: null,
        id: null,
        role: null,
        context: classifyMarkupContext([], relativePath),
        syntax: 'dataset.action literal assignment',
        source: { path: relativePath, line: lineNumber(text, match.index) },
      });
    }
    for (const match of text.matchAll(dynamicDatasetWriter)) {
      if (/^['"]/.test(match[1])) continue;
      dynamicDataActions.push({
        value: null,
        expression: match[1],
        tag: null,
        id: null,
        role: null,
        context: classifyMarkupContext([], relativePath),
        syntax: 'dataset.action dynamic assignment',
        source: { path: relativePath, line: lineNumber(text, match.index) },
      });
    }
    for (const match of text.matchAll(literalAttributeWriter)) {
      dataActions.push({
        value: match[3],
        expression: null,
        tag: null,
        id: null,
        role: null,
        context: classifyMarkupContext([], relativePath),
        syntax: 'setAttribute data-action literal',
        source: { path: relativePath, line: lineNumber(text, match.index) },
      });
    }
    for (const match of text.matchAll(dynamicAttributeWriter)) {
      if (/^\s*['"]/.test(match[2])) continue;
      dynamicDataActions.push({
        value: null,
        expression: match[2].trim(),
        tag: null,
        id: null,
        role: null,
        context: classifyMarkupContext([], relativePath),
        syntax: 'setAttribute data-action dynamic assignment',
        source: { path: relativePath, line: lineNumber(text, match.index) },
      });
    }
  }

  dataActions.sort(
    (left, right) =>
      left.source.path.localeCompare(right.source.path) ||
      left.source.line - right.source.line ||
      left.value.localeCompare(right.value)
  );
  dynamicDataActions.sort(
    (left, right) =>
      left.source.path.localeCompare(right.source.path) || left.source.line - right.source.line
  );
  semanticElements.sort(
    (left, right) =>
      left.source.path.localeCompare(right.source.path) || left.source.line - right.source.line
  );
  const occurrencesByAction = new Map();
  for (const action of dataActions) {
    const values = occurrencesByAction.get(action.value) ?? [];
    values.push(action);
    occurrencesByAction.set(action.value, values);
  }
  const duplicates = [...occurrencesByAction.entries()]
    .filter(([, occurrences]) => occurrences.length > 1)
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([value, occurrences]) => ({ value, occurrenceCount: occurrences.length, occurrences }));
  return {
    dataActions,
    dynamicDataActions,
    duplicateDataActionValues: duplicates,
    contextCommands: {
      occurrences: dataActions.filter((action) => action.context === 'context-menu'),
      dynamicOccurrences: dynamicDataActions.filter((action) => action.context === 'context-menu'),
      duplicateValues: duplicates.filter((entry) =>
        entry.occurrences.some((action) => action.context === 'context-menu')
      ),
      note: 'Stable data-action strings identify declared commands; repeated entries are retained with source lines. This does not establish that a handler runs or that v4 provides an equivalent.',
    },
    semanticElements: {
      occurrences: semanticElements,
      byRole: Object.fromEntries(
        [...new Set(semanticElements.map((entry) => entry.role))]
          .sort()
          .map((role) => [role, semanticElements.filter((entry) => entry.role === role).length])
      ),
      note: 'Explicit role-bearing markup elements are inventoried separately from input/button controls; generic divs are not counted as controls.',
    },
  };
}

function parseV3CommandPaletteIds(relativePath) {
  const text = readText(relativePath);
  const marker = text.indexOf('const defs:');
  const declaration = marker < 0 ? null : text.slice(marker).match(/\]\s*\[\]\s*=\s*\[/);
  const open = declaration ? marker + declaration.index + declaration[0].lastIndexOf('[') : -1;
  if (open < 0)
    return { status: 'not-found', ids: [], source: sourceRef(relativePath, Math.max(marker, 0)) };
  const ids = [];
  let depth = 0;
  let entryHasId = false;
  let inLineComment = false;
  let inBlockComment = false;
  for (let index = open; index < text.length; index += 1) {
    const current = text[index];
    const next = text[index + 1];
    if (inLineComment) {
      if (current === '\n') inLineComment = false;
      continue;
    }
    if (inBlockComment) {
      if (current === '*' && next === '/') {
        inBlockComment = false;
        index += 1;
      }
      continue;
    }
    if (current === '/' && next === '/') {
      inLineComment = true;
      index += 1;
      continue;
    }
    if (current === '/' && next === '*') {
      inBlockComment = true;
      index += 1;
      continue;
    }
    if (current === '"' || current === "'" || current === '`') {
      const quote = current;
      const start = index;
      let value = '';
      index += 1;
      while (index < text.length && text[index] !== quote) {
        if (text[index] === '\\' && index + 1 < text.length) index += 1;
        value += text[index];
        index += 1;
      }
      if (depth === 2 && !entryHasId) {
        ids.push({ id: value, source: sourceRef(relativePath, start, index + 1) });
        entryHasId = true;
      }
      continue;
    }
    if (current === '[') {
      depth += 1;
      if (depth === 2) entryHasId = false;
      continue;
    }
    if (current === ']') {
      if (depth === 2) entryHasId = false;
      depth -= 1;
      if (depth === 0) break;
    }
  }
  return {
    status: ids.length > 0 ? 'parsed' : 'empty',
    ids,
    source: sourceRef(
      relativePath,
      open,
      Math.max(open, text.indexOf('\n    for (const [id, title', open))
    ),
  };
}

function rustBlockEnd(text, openOffset) {
  let depth = 0;
  let inString = false;
  let escaped = false;
  for (let index = openOffset; index < text.length; index += 1) {
    const character = text[index];
    if (inString) {
      if (escaped) {
        escaped = false;
      } else if (character === '\\') {
        escaped = true;
      } else if (character === '"') {
        inString = false;
      }
      continue;
    }
    if (character === '"') {
      inString = true;
    } else if (character === '{') {
      depth += 1;
    } else if (character === '}') {
      depth -= 1;
      if (depth === 0) return index + 1;
    }
  }
  return -1;
}

function parseV4PaletteCommandDescriptors(relativePath) {
  const text = readText(relativePath);
  const functionMarker = 'pub(crate) fn palette_commands(';
  const functionStart = text.indexOf(functionMarker);
  if (functionStart < 0) {
    return {
      status: 'not-found',
      ids: [],
      function: {
        status: 'not-found',
        stateAware: false,
        selectionGuard: false,
        guardedDeleteIds: [],
        source: sourceRef(relativePath, 0),
      },
      trashActionLabel: parseV4TrashActionLabel(relativePath, text),
      source: sourceRef(relativePath, 0),
    };
  }

  const functionOpen = text.indexOf('{', functionStart);
  const functionEnd = functionOpen < 0 ? -1 : rustBlockEnd(text, functionOpen);
  if (functionOpen < 0 || functionEnd < 0) {
    return {
      status: 'unterminated',
      ids: [],
      function: {
        status: 'unterminated',
        stateAware: false,
        selectionGuard: false,
        guardedDeleteIds: [],
        source: sourceRef(relativePath, functionStart),
      },
      trashActionLabel: parseV4TrashActionLabel(relativePath, text),
      source: sourceRef(relativePath, functionStart),
    };
  }

  const signature = text.slice(functionStart, functionOpen + 1);
  const functionText = text.slice(functionOpen, functionEnd);
  const stateAware = /fn\s+palette_commands\s*\(\s*state\s*:\s*&BrowserState\s*\)/.test(signature);
  const guardMatch = functionText.match(
    /if\s+!state\.active_pane_selection\(\)\.is_empty\(\)\s*\{/
  );
  const guardOpen = guardMatch ? functionText.indexOf('{', guardMatch.index) : -1;
  const guardEnd = guardOpen < 0 ? -1 : rustBlockEnd(functionText, guardOpen);
  const selectionGuard = guardMatch !== null && guardEnd > 0;
  const ids = [...functionText.matchAll(/PaletteCommand\s*\{([^{}]*)\}/g)]
    .map((match) => {
      const body = match[1];
      const id = body.match(/\bid\s*:\s*"([^"]+)"/)?.[1] ?? null;
      const labelExpression = body.match(/\blabel\s*:\s*([^,\n]+),/)?.[1]?.trim() ?? null;
      const description = body.match(/\bdescription\s*:\s*"([^"]+)"/)?.[1] ?? null;
      const keywordsBody = body.match(/\bkeywords\s*:\s*&\s*\[([^\]]*)\]/)?.[1] ?? null;
      const keywords = keywordsBody
        ? [...keywordsBody.matchAll(/"([^"]+)"/g)].map((keyword) => keyword[1])
        : null;
      const actionVariant =
        body.match(/\baction\s*:\s*PaletteCommandAction::([A-Za-z0-9_]+)/)?.[1] ?? null;
      const offset = functionOpen + match.index;
      const selectionGuarded =
        selectionGuard && match.index > guardMatch.index && match.index < guardEnd;
      return {
        id,
        labelExpression,
        description,
        keywords,
        actionVariant,
        selectionGuarded,
        source: sourceRef(relativePath, offset, offset + match[0].length),
      };
    })
    .filter((descriptor) => descriptor.id !== null);
  const guardedDeleteIds = ids
    .filter((descriptor) => descriptor.selectionGuarded)
    .map((descriptor) => descriptor.id);
  const trashActionLabel = parseV4TrashActionLabel(relativePath, text);
  const descriptorsComplete =
    ids.length > 0 &&
    ids.every(
      (descriptor) =>
        descriptor.id &&
        descriptor.labelExpression &&
        descriptor.description &&
        Array.isArray(descriptor.keywords) &&
        descriptor.actionVariant
    );
  return {
    status: descriptorsComplete ? 'parsed' : ids.length > 0 ? 'partial' : 'empty',
    ids,
    function: {
      status:
        stateAware &&
        selectionGuard &&
        guardedDeleteIds.length === 2 &&
        guardedDeleteIds.includes('delete') &&
        guardedDeleteIds.includes('delete-permanently')
          ? 'parsed'
          : 'partial',
      stateAware,
      selectionGuard,
      guardedDeleteIds,
      source: sourceRef(relativePath, functionStart, functionEnd),
    },
    trashActionLabel,
    source: sourceRef(relativePath, functionStart, functionEnd),
  };
}

function parseV4TrashActionLabel(relativePath, text = readText(relativePath)) {
  const marker = 'pub(crate) const fn trash_action_label';
  const functionStart = text.indexOf(marker);
  if (functionStart < 0) {
    return {
      status: 'not-found',
      windowsLabel: null,
      otherLabel: null,
      source: sourceRef(relativePath, 0),
    };
  }
  const functionOpen = text.indexOf('{', functionStart);
  const functionEnd = functionOpen < 0 ? -1 : rustBlockEnd(text, functionOpen);
  if (functionOpen < 0 || functionEnd < 0) {
    return {
      status: 'unterminated',
      windowsLabel: null,
      otherLabel: null,
      source: sourceRef(relativePath, functionStart),
    };
  }
  const body = text.slice(functionOpen, functionEnd);
  const labels = body.match(
    /if\s+cfg!\s*\(\s*target_os\s*=\s*"windows"\s*\)\s*\{\s*"([^"]+)"\s*\}\s*else\s*\{\s*"([^"]+)"\s*\}/
  );
  return {
    status: labels ? 'parsed' : 'partial',
    windowsLabel: labels?.[1] ?? null,
    otherLabel: labels?.[2] ?? null,
    source: sourceRef(relativePath, functionStart, functionEnd),
  };
}

function parseV4Identifiers(relativePaths) {
  const identifiers = [];
  for (const relativePath of relativePaths) {
    const text = readText(relativePath);
    const patterns = [
      /\.key\s*\(\s*"([^"]+)"\s*\)/g,
      /\.key\s*\(\s*format!\s*\(\s*"([^"]*)"/g,
      /\bcontrol\s*\(\s*"[^"]*"\s*,\s*"([^"]+)"/g,
      /\bIconButtonSpec::new\s*\(\s*"([^"]+)"/g,
    ];
    for (const pattern of patterns) {
      for (const match of text.matchAll(pattern)) {
        const offset = match.index;
        identifiers.push({
          value: match[1],
          source: sourceRef(relativePath, offset, offset + match[0].length),
        });
      }
    }
  }
  const unique = new Map();
  for (const identifier of identifiers) {
    const key = `${identifier.value}\0${identifier.source.path}\0${identifier.source.lineStart}`;
    unique.set(key, identifier);
  }
  return [...unique.values()].sort(
    (left, right) =>
      left.value.localeCompare(right.value) ||
      left.source.path.localeCompare(right.source.path) ||
      left.source.lineStart - right.source.lineStart
  );
}

function parseV3SettingsMappings(relativePath, settingsControlIds) {
  const text = readText(relativePath);
  const mappings = [];
  const mappingPattern = /\[\s*(['"])([^'"]+)\1\s*,\s*(['"])([A-Za-z][A-Za-z0-9]*)\3/g;
  for (const match of text.matchAll(mappingPattern)) {
    if (!settingsControlIds.has(match[2])) continue;
    let name = 'unknown';
    for (const declaration of text.matchAll(/export const\s+([A-Z_]+)\s*:/g)) {
      if (declaration.index > match.index) break;
      name = declaration[1];
    }
    mappings.push({
      controlId: match[2],
      settingField: match[4],
      mapping: name,
      source: sourceRef(relativePath, match.index, match.index + match[0].length),
    });
  }
  return mappings;
}

function parseV3NativeRegistrations(relativePath) {
  const text = readText(relativePath);
  const match = text.match(
    /\.invoke_handler\s*\(\s*tauri::generate_handler!\s*\[([\s\S]*?)\]\s*\)/m
  );
  if (!match) return { status: 'not-found', registrations: [], source: sourceRef(relativePath, 0) };
  const bodyOffset = match.index + match[0].indexOf(match[1]);
  const body = match[1].replace(/\/\/[^\r\n]*/g, (comment) => comment.replace(/[^\r\n]/g, ' '));
  const registrations = [];
  for (const item of body.matchAll(/[A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*/g)) {
    const qualifiedName = item[0];
    const parts = qualifiedName.split('::');
    registrations.push({
      command: parts.at(-1),
      module: parts.length > 1 ? parts.slice(0, -1).join('::') : null,
      source: sourceRef(
        relativePath,
        bodyOffset + item.index,
        bodyOffset + item.index + item[0].length
      ),
    });
  }
  return {
    status: registrations.length > 0 ? 'parsed' : 'empty',
    registrations,
    source: sourceRef(relativePath, match.index, match.index + match[0].length),
  };
}

function parseRendererInvocations(modulePaths) {
  const invocations = [];
  const dynamicInvocations = [];
  let dynamicCount = 0;
  const callPattern = /\binvoke(?:\s*<[^>]*>)?\s*\(/g;
  for (const relativePath of modulePaths) {
    const text = readText(relativePath);
    for (const match of text.matchAll(callPattern)) {
      const afterCall = text.slice(match.index + match[0].length);
      const command = afterCall.match(/^\s*(['"])([^'"]+)\1/);
      if (!command) {
        dynamicCount += 1;
        const expression = afterCall.match(/^\s*([A-Za-z_$][\w$]*(?:\.[A-Za-z_$][\w$]*)*)/);
        dynamicInvocations.push({
          expression: expression?.[1] ?? null,
          source: sourceRef(relativePath, match.index, match.index + match[0].length),
        });
        continue;
      }
      const commandOffset =
        match.index + match[0].length + command.index + command[0].indexOf(command[2]);
      invocations.push({
        command: command[2],
        source: sourceRef(relativePath, commandOffset, commandOffset + command[2].length),
      });
    }
  }
  return { invocations, dynamicInvocations, dynamicCount };
}

function groupControlGaps(controls) {
  return controls
    .filter((control) => ['settings', 'toolbar', 'utility', 'dialog'].includes(control.context))
    .map((control) => ({
      id: control.id,
      tag: control.tag,
      context: control.context,
      source: control.source,
    }));
}

const rendererModules = listFiles(
  'src',
  (relativePath) => codeExtensionPattern.test(relativePath) && !testPathPattern.test(relativePath)
);
const v4ShellSources = listFiles(
  'crates/iyeris-app/src',
  (relativePath) => /\/shell[^/]*\.rs$/.test(relativePath) || /\/main\.rs$/.test(relativePath)
);
const v3CurrentSourcePaths = [
  ...listFiles('src', isV3ProductSourcePath),
  ...listFiles('src-tauri/src', isV3ProductSourcePath),
].sort();
const v3TagSourcePaths = gitTreePaths(v3Tag, ['src', 'src-tauri/src']).filter(
  isV3ProductSourcePath
);
const v3InputSources = [...v3CurrentSourcePaths, 'package.json'];
const v4InputSources = [...v4ShellSources, 'crates/iyeris-core/src/settings_v4_types.rs'];
const allInputSources = [...new Set([...v3InputSources, ...v4InputSources])].sort();
for (const relativePath of allInputSources) addSource(relativePath);

const v3TagSourceFiles = v3TagSourcePaths.flatMap((relativePath) => {
  const bytes = gitBytes(['show', `${v3Tag}:${relativePath}`]);
  return bytes ? [{ path: relativePath, sha256: hash(bytes) }] : [];
});
const v3TagSourceSet = new Map(v3TagSourceFiles.map((source) => [source.path, source.sha256]));
const v3WorkingSourceFiles = v3CurrentSourcePaths.map((relativePath) => ({
  path: relativePath,
  sha256: outputSources.get(relativePath).sha256,
}));
const v3WorkingSourceSet = new Map(
  v3WorkingSourceFiles.map((source) => [source.path, source.sha256])
);
const v3SourceDifferences = [...new Set([...v3TagSourceSet.keys(), ...v3WorkingSourceSet.keys()])]
  .sort()
  .flatMap((relativePath) => {
    const taggedSha256 = v3TagSourceSet.get(relativePath) ?? null;
    const workingSha256 = v3WorkingSourceSet.get(relativePath) ?? null;
    if (taggedSha256 === workingSha256) return [];
    return [
      {
        path: relativePath,
        status: taggedSha256 === null ? 'added' : workingSha256 === null ? 'removed' : 'modified',
        taggedSha256,
        workingSha256,
      },
    ];
  });
const gitTrackedV3SourceChanges = gitNulPaths([
  'diff',
  '--no-renames',
  '--name-only',
  '-z',
  v3Tag,
  '--',
  'src',
  'src-tauri/src',
]);
const gitUntrackedV3SourcePaths = gitNulPaths([
  'ls-files',
  '--others',
  '--exclude-standard',
  '-z',
  '--',
  'src',
  'src-tauri/src',
]);
if (gitTrackedV3SourceChanges === null || gitUntrackedV3SourcePaths === null) {
  throw new Error('Git could not enumerate v3 source changes for the source parity check');
}
const gitDiffTrackedProductSourcePaths = gitTrackedV3SourceChanges
  .filter(isV3ProductSourcePath)
  .sort();
const gitUntrackedProductSourcePaths = gitUntrackedV3SourcePaths
  .filter(isV3ProductSourcePath)
  .sort();
const gitV3SourceDifferencePaths = [
  ...new Set([...gitDiffTrackedProductSourcePaths, ...gitUntrackedProductSourcePaths]),
].sort();
const hashV3SourceDifferencePaths = v3SourceDifferences.map((difference) => difference.path).sort();
const gitSourceComparisonMatches =
  JSON.stringify(gitV3SourceDifferencePaths) === JSON.stringify(hashV3SourceDifferencePaths);
if (!gitSourceComparisonMatches) {
  throw new Error(
    `v3 source hash differences disagree with git diff: hash=${JSON.stringify(hashV3SourceDifferencePaths)} git=${JSON.stringify(gitV3SourceDifferencePaths)}`
  );
}
const v3TagPackageJson = gitBytes(['show', `${v3Tag}:package.json`]);
const v3TagPackageVersion = v3TagPackageJson
  ? JSON.parse(v3TagPackageJson.toString('utf8')).version
  : null;

const packageJson = JSON.parse(readText('package.json'));
const shortcutsV3 = parseShortcutDefinitions('src/shortcuts.ts');
const shortcutsV4 = parseV4SettingIdDispatch('crates/iyeris-app/src/shell_shortcuts.rs');
const v3ShortcutIds = shortcutsV3.definitions.map((entry) => entry.id);
const v4DispatchIds = shortcutsV4.dispatch.map((entry) => entry.id);
const v4DispatchIdSet = new Set(v4DispatchIds);
const v3DispatchIdSet = new Set(v3ShortcutIds);
for (const id of ['toggle-sidebar', 'zoom-in', 'zoom-out', 'zoom-reset']) {
  if (!v4DispatchIdSet.has(id)) {
    throw new Error(`v4 ordered setting-id dispatch no longer identifies ${id}`);
  }
}

const parsedControls = parseV3Controls('src/index.html');
const relevantControls = groupControlGaps(parsedControls.controls);
const v4Identifiers = parseV4Identifiers(v4ShellSources);
const v4IdentifierSet = new Set(v4Identifiers.map((identifier) => identifier.value));
const controlsWithExactV4Identifier = relevantControls.filter((control) =>
  v4IdentifierSet.has(control.id)
);
const controlsWithoutExactV4Identifier = relevantControls.filter(
  (control) => !v4IdentifierSet.has(control.id)
);
const parsedMarkup = parseV3MarkupInventory([...rendererModules, 'src/index.html']);
const v3CommandPalette = parseV3CommandPaletteIds('src/rendererCommandPalette.ts');
const v4PaletteDescriptors = parseV4PaletteCommandDescriptors(
  'crates/iyeris-app/src/shell_shortcuts.rs'
);
const v3PaletteIds = v3CommandPalette.ids.map((entry) => entry.id);
const v4PaletteDispatchEntries = shortcutsV4.dispatch
  .filter((entry) => entry.id !== 'command-palette')
  .map((entry) => ({ ...entry, kind: 'setting-id-dispatch' }));
const v4PaletteLiteralEntries = v4PaletteDescriptors.ids.map((entry) => ({
  ...entry,
  kind: 'literal-palette-descriptor',
}));
const v4PaletteDefinitions = [...v4PaletteDispatchEntries, ...v4PaletteLiteralEntries];
const v4PaletteIds = [...new Set(v4PaletteDefinitions.map((entry) => entry.id))];
const v4PaletteIdSet = new Set(v4PaletteIds);
const v3PaletteIdSet = new Set(v3PaletteIds);
for (const id of ['toggle-sidebar', 'zoom-in', 'zoom-out', 'zoom-reset']) {
  if (!v4PaletteIdSet.has(id)) {
    throw new Error(`v4 command palette inventory no longer identifies ${id}`);
  }
}
const knownV3PaletteCounterparts = [
  {
    v3Id: 'toggle-preview',
    v4Id: 'toggle-preview-panel',
    reason: 'The preview toggle has a renamed v4 setting-id; this maps identifiers only.',
  },
];
const knownCounterpartByV3Id = new Map(
  knownV3PaletteCounterparts.map((counterpart) => [counterpart.v3Id, counterpart])
);
const v3PaletteCoverageEntries = v3PaletteIds.map((id) => {
  const counterpart = knownCounterpartByV3Id.get(id) ?? null;
  const exactCandidate = v4PaletteIdSet.has(id);
  const mappedCandidate = counterpart !== null && v4PaletteIdSet.has(counterpart.v4Id);
  return {
    id,
    exactV4PaletteIdCandidate: exactCandidate,
    knownV4Counterpart: counterpart,
    coveredByV4PaletteIdCandidate: exactCandidate || mappedCandidate,
  };
});
const missingV3PaletteIds = v3PaletteCoverageEntries
  .filter((entry) => !entry.coveredByV4PaletteIdCandidate)
  .map((entry) => entry.id);
const mappedV3PaletteIds = v3PaletteCoverageEntries.filter(
  (entry) => !entry.exactV4PaletteIdCandidate && entry.coveredByV4PaletteIdCandidate
);
const v4OnlyPaletteIds = v4PaletteIds.filter(
  (id) => !v3PaletteIdSet.has(id) && !knownV3PaletteCounterparts.some((entry) => entry.v4Id === id)
);
parsedMarkup.contextCommands.identifierComparison = {
  exactV4KeyMatches: parsedMarkup.contextCommands.occurrences.filter((entry) =>
    v4IdentifierSet.has(entry.value)
  ),
  withoutExactV4KeyMatch: parsedMarkup.contextCommands.occurrences.filter(
    (entry) => !v4IdentifierSet.has(entry.value)
  ),
  interpretation:
    'Exact string matching is only a namespace comparison. A mismatch may mean a renamed or differently composed v4 action; it does not prove absent behavior.',
};
const contextCounts = Object.fromEntries(
  ['settings', 'toolbar', 'utility', 'dialog'].map((context) => [
    context,
    parsedControls.controls.filter((control) => control.context === context).length,
  ])
);

const settingsControlIds = new Set(
  parsedControls.controls
    .filter((control) => control.context === 'settings')
    .map((control) => control.id)
);
const v3SettingsMappings = parseV3SettingsMappings(
  'src/rendererSettingsMappings.ts',
  settingsControlIds
);
const settingsModelText = readText('crates/iyeris-core/src/settings_v4_types.rs');
const settingsModelParsed = camelToSnakeFieldSet(settingsModelText);
const settingsModelFields = new Set(settingsModelParsed.fields);
const settingsFieldCoverage = v3SettingsMappings.map((mapping) => {
  const rustField = camelToSnake(mapping.settingField);
  return {
    ...mapping,
    rustField,
    presentInV4SettingsModel: settingsModelFields.has(rustField),
  };
});
const missingV4SettingsModelFields = settingsFieldCoverage.filter(
  (entry) => !entry.presentInV4SettingsModel
);

const nativeV3 = parseV3NativeRegistrations('src-tauri/src/main.rs');
const rendererInvokeData = parseRendererInvocations(rendererModules);
const dynamicInputInventory = classifyDynamicInputs({
  homeSource: readText('src/home.ts'),
  sidebarSource: readText('src/rendererSidebar.ts'),
  tauriApiSource: readText('src/tauri-api.ts'),
  dynamicDataActions: parsedMarkup.dynamicDataActions,
  dynamicRendererInvocations: rendererInvokeData.dynamicInvocations,
});
const nativeRegistrationNames = new Set(nativeV3.registrations.map((entry) => entry.command));
const unregisteredRendererInvocations = rendererInvokeData.invocations.filter(
  (entry) => !nativeRegistrationNames.has(entry.command)
);
const missingV3ShortcutIds = v3ShortcutIds.filter((id) => !v4DispatchIdSet.has(id));
const v4OnlyShortcutIds = v4DispatchIds.filter((id) => !v3DispatchIdSet.has(id));
const nativeV4Text = readText('crates/iyeris-app/src/main.rs');
const nativeV4HasTauriRegistration = /\.invoke_handler\s*\(\s*tauri::generate_handler!/m.test(
  nativeV4Text
);

const gaps = [];
if (missingV3ShortcutIds.length > 0) {
  gaps.push({
    id: 'v3-shortcut-ids-without-v4-setting-id-dispatch',
    category: 'shortcut setting-id dispatch',
    summary:
      'These v3 shortcut ids have no matching id in the parsed v4 ordered setting-id dispatch.',
    items: missingV3ShortcutIds.map((id) => ({
      id,
      v3Source: shortcutsV3.definitions.find((entry) => entry.id === id)?.source ?? null,
      v4DispatchSource: shortcutsV4.mappingSource,
    })),
    interpretation:
      'Static identifier gap only; this inventory does not establish runtime key handling.',
  });
}
if (missingV3PaletteIds.length > 0) {
  gaps.push({
    id: 'v3-command-palette-ids-without-v4-palette-candidate',
    category: 'command palette identifiers',
    summary:
      'These v3 palette ids have no exact or known mapped id among the parsed v4 palette command candidates.',
    items: missingV3PaletteIds.map((id) => ({
      id,
      v3Source: v3CommandPalette.ids.find((entry) => entry.id === id)?.source ?? null,
      v4CandidateSources: v4PaletteDefinitions
        .filter((entry) => entry.id === id)
        .map(({ kind, source }) => ({ kind, source })),
    })),
    interpretation:
      'Static identifier evidence only; this does not establish runtime command visibility or behavior.',
  });
}
if (controlsWithoutExactV4Identifier.length > 0) {
  gaps.push({
    id: 'v3-controls-without-exact-v4-key-identifier',
    category: 'settings, toolbar, utility, and dialog control identifiers',
    summary:
      'These identified v3 controls have no exact string match among statically parsed v4 Rune keys.',
    items: controlsWithoutExactV4Identifier,
    interpretation:
      'An unmatched identifier does not rule out a renamed or differently composed v4 equivalent.',
  });
}
const utilityControlsWithoutExactV4Identifier = controlsWithoutExactV4Identifier.filter(
  (control) => control.context === 'utility'
);
if (utilityControlsWithoutExactV4Identifier.length > 0) {
  gaps.push({
    id: 'v3-utility-controls-without-exact-v4-key-identifier',
    category: 'utility drawer controls',
    summary:
      'These v3 utility drawer controls have no exact key identifier in the parsed v4 shell sources.',
    items: utilityControlsWithoutExactV4Identifier,
    interpretation:
      'Static identifier evidence only; it cannot determine whether the feature is absent or renamed.',
  });
}
if (missingV4SettingsModelFields.length > 0) {
  gaps.push({
    id: 'v3-setting-fields-missing-from-v4-settings-model',
    category: 'settings data model',
    summary:
      'These fields mapped by the v3 settings UI do not appear in the parsed v4 Settings struct.',
    items: missingV4SettingsModelFields.map((entry) => ({
      controlId: entry.controlId,
      settingField: entry.settingField,
      rustField: entry.rustField,
      source: entry.source,
    })),
    interpretation:
      'This compares declared setting fields only; it does not establish save, load, or UI behavior.',
  });
}
const unregisteredCommands = [
  ...new Set(unregisteredRendererInvocations.map((entry) => entry.command)),
].sort();
if (unregisteredCommands.length > 0) {
  gaps.push({
    id: 'v3-renderer-invocations-without-parsed-registration',
    category: 'native invoke registration',
    summary:
      'These literal v3 renderer invoke names are absent from the parsed v3 Tauri handler list.',
    items: unregisteredCommands.map((command) => ({
      command,
      rendererSources: unregisteredRendererInvocations.filter((entry) => entry.command === command),
    })),
    interpretation:
      'The parser only sees literal invoke names and one generate_handler list; inspect dynamic registrations separately.',
  });
}

const sourceRecords = [...outputSources.values()].sort((left, right) =>
  left.path.localeCompare(right.path)
);
const sourceFingerprintSha256 = fingerprint(sourceRecords);
const v3WorkingFingerprintSha256 = fingerprint(v3WorkingSourceFiles);
const v3TaggedFingerprintSha256 = fingerprint(v3TagSourceFiles);
const v4SourceFingerprintSha256 = fingerprint(
  v4InputSources.map((relativePath) => ({
    path: relativePath,
    sha256: outputSources.get(relativePath).sha256,
  }))
);
const v3TagCommit = gitValue(['rev-parse', `${v3Tag}^{commit}`]);
const v3TagTree = gitValue(['rev-parse', `${v3Tag}^{tree}`]);
const v4HeadCommit = gitValue(['rev-parse', 'HEAD']);
const v4HeadTree = gitValue(['rev-parse', 'HEAD^{tree}']);
const candidateIdentity = collectCandidateIdentity(root, v4HeadCommit, v4HeadTree);
const v4ShellRegistrationRef = sourceRef(
  'crates/iyeris-app/src/main.rs',
  0,
  Math.min(nativeV4Text.length, 1800)
);
const unverifiedAreas = [
  'UI behavior and control reachability',
  'semantic equivalence for controls with renamed identifiers',
  'data-action and palette id matches do not prove a reachable command or equivalent',
  'platform-specific runtime behavior',
  'native operation completion and persisted results',
];
const completeness = {
  status: 'incomplete',
  complete: false,
  gapGroups: gaps.length,
  staticInventoryProvesBehavior: false,
  unverifiedAreas,
  explanation:
    'This artifact inventories source declarations and identifiers. It does not prove that controls render, respond, persist, or behave equivalently.',
};

const artifact = {
  schemaVersion: 1,
  tool: 'scripts/check-v3-parity.mjs',
  reference: {
    v3TaggedSource: {
      tag: v3Tag,
      commit: v3TagCommit,
      tree: v3TagTree,
      packageVersion: v3TagPackageVersion,
      sourceFingerprintSha256: v3TaggedFingerprintSha256,
      sourceFiles: v3TagSourceFiles,
    },
    v3WorkingSource: {
      packageVersion: packageJson.version,
      sourceFingerprintSha256: v3WorkingFingerprintSha256,
      matchesTaggedSource: v3SourceDifferences.length === 0,
      differenceCount: v3SourceDifferences.length,
      differences: v3SourceDifferences,
      sourceFiles: v3WorkingSourceFiles,
      gitDiffEvidence: {
        command: `git diff --no-renames --name-only ${v3Tag} -- src src-tauri/src`,
        trackedChangedProductSources: gitDiffTrackedProductSourcePaths,
        untrackedProductSources: gitUntrackedProductSourcePaths,
        combinedProductSourceDifferencePaths: gitV3SourceDifferencePaths,
        hashDifferencePaths: hashV3SourceDifferencePaths,
        agreesWithHashComparison: gitSourceComparisonMatches,
        scopeNote:
          'Both tagged and working source manifests include src renderer product assets and src-tauri/src Rust product sources, with tests/spec files excluded. Git tracked changes and untracked product sources are checked independently against the hash diff.',
      },
      comparisonNote:
        'Compares working src renderer assets and src-tauri/src Rust product sources, excluding test/spec files, with the exact v3.1.0 tag tree. Differences are listed by path and SHA-256 and cross-checked with Git.',
    },
    v4HeadAndWorkingSource: {
      headCommit: v4HeadCommit,
      headTree: v4HeadTree,
      sourceFingerprintSha256: v4SourceFingerprintSha256,
      sourceFiles: v4InputSources.map((relativePath) => ({
        path: relativePath,
        sha256: outputSources.get(relativePath).sha256,
      })),
      fingerprintNote:
        'The commit and tree identify the v4 base; this working-source fingerprint covers current Rune shell and v4 Settings model files.',
    },
    mixedWorkingTreeFingerprintSha256: sourceFingerprintSha256,
    mixedFingerprintNote:
      'SHA-256 over sorted paths and current working-tree file SHA-256 values in the source manifest, including v3 renderer/native sources, v4 shell/model sources, and package.json.',
  },
  candidateIdentity,
  sources: sourceRecords,
  renderer: {
    scope: 'src/**/*.ts,js,tsx,jsx,mts,cts,mjs,cjs source modules; test/spec files excluded',
    modules: rendererModules.map((relativePath) => ({
      path: relativePath,
      lines: outputSources.get(relativePath).lines,
      sha256: outputSources.get(relativePath).sha256,
      source: { path: relativePath, lineStart: 1, lineEnd: outputSources.get(relativePath).lines },
    })),
    testFilesExcluded: true,
  },
  shortcuts: {
    v3: {
      source: shortcutsV3.source,
      parseStatus: shortcutsV3.status,
      declaredCount: shortcutsV3.definitions.length,
      definitions: shortcutsV3.definitions,
    },
    v4: {
      orderedVariants: shortcutsV4.orderedVariants,
      settingIdSource: shortcutsV4.mappingSource,
      orderSource: shortcutsV4.orderSource,
      parseStatus: shortcutsV4.status,
      settingIdDispatch: shortcutsV4.dispatch,
    },
    coverage: {
      v3DeclaredCount: v3ShortcutIds.length,
      v4DispatchedCount: shortcutsV4.dispatch.length,
      matchedCount: v3ShortcutIds.filter((id) => v4DispatchIdSet.has(id)).length,
      missingInV4: missingV3ShortcutIds,
      onlyInV4: v4OnlyShortcutIds,
      entries: v3ShortcutIds.map((id) => ({ id, v4SettingIdDispatched: v4DispatchIdSet.has(id) })),
      evidenceLimit:
        'The v4 id is counted only when it appears in both ShortcutAction::ORDERED and the setting_id match arms; this does not prove the action works.',
    },
  },
  ui: {
    source: {
      path: 'src/index.html',
      lineStart: 1,
      lineEnd: outputSources.get('src/index.html').lines,
    },
    parser: {
      status: parsedControls.status,
      interactiveTags: [...interactiveTags].sort(),
      requiresId: true,
      note: 'Counts identified interactive tags only; div/span containers are never counted as controls.',
    },
    controls: parsedControls.controls,
    contextCounts,
    unkeyedInteractiveControlCounts: parsedControls.unkeyedCounts,
    duplicateControlIds: parsedControls.duplicateIds,
    v4KeyIdentifiers: v4Identifiers,
    exactV4IdentifierMatches: controlsWithExactV4Identifier,
    noExactV4IdentifierMatch: controlsWithoutExactV4Identifier,
    utilityNoExactV4IdentifierMatch: utilityControlsWithoutExactV4Identifier,
    dataActionInventory: {
      occurrences: parsedMarkup.dataActions,
      dynamicOccurrences: parsedMarkup.dynamicDataActions,
      duplicateValues: parsedMarkup.duplicateDataActionValues,
      contextCommands: parsedMarkup.contextCommands,
      note: 'These static data-action declarations include id-less context-menu actions; duplicate values retain every source occurrence.',
      dynamicClassification:
        'Templated or generated data-action values are classified only when the current source expression and its finite source catalog match the reviewed dynamicInputMappings; this remains static inventory evidence.',
    },
    semanticElements: parsedMarkup.semanticElements,
    commandPalette: {
      v3Source: v3CommandPalette.source,
      v3ParseStatus: v3CommandPalette.status,
      v3Ids: v3CommandPalette.ids,
      v4CandidateSources: {
        orderedSettingIdDispatch: shortcutsV4.mappingSource,
        literalPaletteDescriptors: v4PaletteDescriptors.source,
        paletteCommandFunction: v4PaletteDescriptors.function.source,
        trashActionLabel: v4PaletteDescriptors.trashActionLabel.source,
      },
      v4ExplicitDescriptorParseStatus: v4PaletteDescriptors.status,
      v4ExplicitDescriptors: v4PaletteDescriptors.ids,
      v4PaletteCommandFunction: v4PaletteDescriptors.function,
      v4TrashActionLabel: v4PaletteDescriptors.trashActionLabel,
      v4CandidateDefinitions: v4PaletteDefinitions,
      v4CandidateIds: v4PaletteIds,
      knownIdCounterparts: knownV3PaletteCounterparts,
      coverage: {
        v3DeclaredCount: v3PaletteIds.length,
        v4CandidateCount: v4PaletteIds.length,
        exactMatchCount: v3PaletteCoverageEntries.filter((entry) => entry.exactV4PaletteIdCandidate)
          .length,
        knownMappedCount: mappedV3PaletteIds.length,
        coveredCount: v3PaletteCoverageEntries.filter(
          (entry) => entry.coveredByV4PaletteIdCandidate
        ).length,
        missingInV4: missingV3PaletteIds,
        onlyInV4: v4OnlyPaletteIds,
        mappedIds: mappedV3PaletteIds.map((entry) => ({
          v3Id: entry.id,
          v4Id: entry.knownV4Counterpart.v4Id,
          reason: entry.knownV4Counterpart.reason,
          v3Source: v3CommandPalette.ids.find((candidate) => candidate.id === entry.id)?.source,
          v4Source: v4PaletteDefinitions.find(
            (candidate) => candidate.id === entry.knownV4Counterpart.v4Id
          )?.source,
        })),
        entries: v3PaletteCoverageEntries,
      },
      evidenceLimit:
        'Candidates combine v4 ordered setting-id dispatch ids with literal PaletteCommand descriptors. The toggle-preview mapping is identifier evidence only; this does not prove commands are displayed, configured, or working.',
      configuredActionsTested: false,
    },
    v3SettingsMappings: settingsFieldCoverage,
    v4SettingsModel: {
      source: {
        path: 'crates/iyeris-core/src/settings_v4_types.rs',
        lineStart: 1,
        lineEnd: outputSources.get('crates/iyeris-core/src/settings_v4_types.rs').lines,
      },
      parseStatus: settingsModelParsed.status,
      rustFields: settingsModelParsed.fields,
      v3MappedFieldMissingCount: missingV4SettingsModelFields.length,
    },
    behaviorVerified: false,
    behaviorEvidence:
      'Static HTML and Rust identifier parsing only; no UI launch, interaction, or persistence checks are performed.',
  },
  dynamicInputs: dynamicInputInventory,
  native: {
    v3: {
      framework: 'Tauri',
      registrationParseStatus: nativeV3.status,
      registrationSource: nativeV3.source,
      registrations: nativeV3.registrations,
      rendererInvocations: rendererInvokeData.invocations,
      dynamicRendererInvokeCount: rendererInvokeData.dynamicCount,
      dynamicRendererInvocations: rendererInvokeData.dynamicInvocations,
      unregisteredLiteralInvocations: unregisteredRendererInvocations,
      registrationCoverage: {
        registeredCount: nativeV3.registrations.length,
        literalRendererInvocationCount: rendererInvokeData.invocations.length,
        literalCommandsMissingRegistration: unregisteredCommands,
      },
    },
    v4: {
      framework: 'Rune shell with direct Rust core calls',
      registrationStatus: nativeV4HasTauriRegistration
        ? 'tauri-registration-found'
        : 'not-applicable-rune-shell',
      registrationSource: v4ShellRegistrationRef,
      note: 'The v4 app main source has no parsed Tauri generate_handler registration; this inventory does not enumerate or prove direct core operations.',
    },
  },
  gaps,
  completeness,
};

fs.mkdirSync(path.dirname(artifactPath), { recursive: true });
function currentLedgerEvaluation() {
  const ledger = JSON.parse(
    fs.readFileSync(path.join(root, 'docs', 'V3-PARITY-LEDGER.json'), 'utf8')
  );
  return evaluateLedger({
    root,
    artifact,
    ledger,
    evidence: loadEvidence(root),
    candidateIdentity: artifact.candidateIdentity,
  });
}

function captureCommand(runner) {
  if (runner === 'v3-reference') {
    return {
      command: process.execPath,
      args: ['scripts/smoke-browser.js'],
      env: {
        ...process.env,
        IYERIS_SMOKE_ARTIFACT: evidenceRunners[runner].outputPath,
      },
      timeout: 600_000,
    };
  }
  if (runner === 'v4-headless') {
    return {
      command: process.execPath,
      args: ['scripts/check-app-headless.mjs'],
      env: process.env,
      timeout: V4_HEADLESS_WHOLE_SUITE_TIMEOUT_MS,
    };
  }
  return {
    command: 'cargo',
    args: ['run', '--locked', '-p', 'iyeris-e2e'],
    env: process.env,
    timeout: 1_200_000,
  };
}

function waitForEvidenceLock(lockPath) {
  const timeoutAt = Date.now() + 60_000;
  const staleAfterMs = 60_000;
  const delay = new Int32Array(new SharedArrayBuffer(4));
  const token = randomUUID();

  while (true) {
    let lockFd;
    try {
      lockFd = fs.openSync(lockPath, 'wx', 0o600);
      fs.writeFileSync(
        lockFd,
        JSON.stringify({ pid: process.pid, token, createdAt: new Date().toISOString() })
      );
      fs.closeSync(lockFd);
      return token;
    } catch (error) {
      if (lockFd !== undefined) {
        try {
          fs.closeSync(lockFd);
        } catch {}
        try {
          fs.unlinkSync(lockPath);
        } catch {}
      }
      if (error.code !== 'EEXIST') throw error;

      let owner;
      let lockStat;
      try {
        owner = JSON.parse(fs.readFileSync(lockPath, 'utf8'));
      } catch (readError) {
        if (readError.code === 'ENOENT') continue;
      }
      try {
        lockStat = fs.statSync(lockPath);
      } catch (statError) {
        if (statError.code === 'ENOENT') continue;
        throw statError;
      }

      let ownerIsAlive = true;
      if (Number.isSafeInteger(owner?.pid) && owner.pid > 0) {
        try {
          process.kill(owner.pid, 0);
        } catch (ownerError) {
          ownerIsAlive = ownerError.code !== 'ESRCH';
        }
      } else if (lockStat && Date.now() - lockStat.mtimeMs > staleAfterMs) {
        ownerIsAlive = false;
      }

      if (!ownerIsAlive) {
        try {
          const currentStat = fs.statSync(lockPath);
          if (currentStat.dev === lockStat.dev && currentStat.ino === lockStat.ino) {
            if (owner?.token) {
              const currentOwner = JSON.parse(fs.readFileSync(lockPath, 'utf8'));
              if (currentOwner.token === owner.token) fs.unlinkSync(lockPath);
            } else {
              fs.unlinkSync(lockPath);
            }
          }
        } catch (staleError) {
          if (staleError.code !== 'ENOENT') throw staleError;
        }
        continue;
      }

      if (Date.now() >= timeoutAt) {
        throw new Error(`timed out waiting for candidate evidence merge lock ${lockPath}`, {
          cause: error,
        });
      }
      Atomics.wait(delay, 0, 0, 25);
    }
  }
}

function writeJsonAtomically(fullPath, value) {
  fs.mkdirSync(path.dirname(fullPath), { recursive: true });
  const temporaryPath = `${fullPath}.${process.pid}.${randomUUID()}.tmp`;
  try {
    fs.writeFileSync(temporaryPath, `${JSON.stringify(value, null, 2)}\n`, {
      encoding: 'utf8',
      flag: 'wx',
    });
    fs.renameSync(temporaryPath, fullPath);
  } finally {
    fs.rmSync(temporaryPath, { force: true });
  }
}

function releaseEvidenceLock(lockPath, lockToken) {
  let owner;
  try {
    owner = JSON.parse(fs.readFileSync(lockPath, 'utf8'));
  } catch (error) {
    if (error.code === 'ENOENT') return;
    throw error;
  }
  if (owner.token === lockToken) fs.unlinkSync(lockPath);
}

function withEvidenceLock(lockPath, action) {
  const lockToken = waitForEvidenceLock(lockPath);
  try {
    const result = action();
    releaseEvidenceLock(lockPath, lockToken);
    return result;
  } catch (error) {
    try {
      releaseEvidenceLock(lockPath, lockToken);
    } catch (releaseError) {
      process.stderr.write(
        `Could not release candidate evidence merge lock after failure: ${releaseError.message}\n`
      );
    }
    throw error;
  }
}

function mergeEvidenceRecord(root, record, expectedIdentity) {
  const fullPath = path.join(root, evidencePath);
  const lockPath = `${fullPath}.lock`;
  withEvidenceLock(lockPath, () => {
    let prior;
    try {
      prior = loadEvidence(root);
    } catch (error) {
      throw new Error(`cannot append candidate evidence: ${error.message}`, { cause: error });
    }
    if (prior && (prior.schemaVersion !== 1 || !Array.isArray(prior.runs))) {
      throw new Error(
        'cannot append candidate evidence: existing evidence sidecar has an invalid schema'
      );
    }
    const priorRuns = prior?.runs || [];
    const runs = priorRuns.filter(
      (entry) =>
        !(
          entry.runner === record.runner &&
          entry.host === record.host &&
          (entry.candidateFingerprintSha256 || entry.referenceFingerprintSha256) ===
            expectedIdentity
        )
    );
    runs.push(record);
    writeJsonAtomically(fullPath, {
      schemaVersion: 1,
      tool: 'scripts/check-v3-parity.mjs',
      runs,
    });
  });
}

function captureEvidence(runner) {
  const host = normalizeHost(process.platform);
  const config = evidenceRunners[runner];
  const beforeIdentity = collectCandidateIdentity(root, v4HeadCommit, v4HeadTree);
  const expectedIdentity =
    runner === 'v3-reference'
      ? artifact.reference.v3TaggedSource.sourceFingerprintSha256
      : artifact.candidateIdentity.candidateFingerprintSha256;
  const archivePath = evidenceArchivePath(runner, host, expectedIdentity || '');
  const startedAt = new Date().toISOString();
  const runOutputPath = path.join(root, config.outputPath);
  let runnerExitCode = 1;
  let runnerError = null;
  const appendRunnerError = (message) => {
    runnerError = runnerError ? `${runnerError}; ${message}` : message;
  };

  if (!host || !archivePath) {
    runnerError = 'unsupported evidence host or invalid source fingerprint';
  } else if (
    runner !== 'v3-reference' &&
    beforeIdentity.candidateFingerprintSha256 !==
      artifact.candidateIdentity.candidateFingerprintSha256
  ) {
    runnerError = 'candidate sources changed after inventory generation';
  } else if (
    runner === 'v3-reference' &&
    artifact.reference.v3WorkingSource.matchesTaggedSource !== true
  ) {
    runnerError = 'v3 working product sources differ from the pinned v3.1.0 tag';
  } else {
    fs.mkdirSync(path.dirname(runOutputPath), { recursive: true });
    fs.rmSync(runOutputPath, { force: true });
    process.stdout.write(`Capturing ${runner} evidence on ${host}...\n`);
    const command = captureCommand(runner);
    const result = spawnSync(command.command, command.args, {
      cwd: root,
      encoding: 'utf8',
      shell: false,
      stdio: 'inherit',
      windowsHide: true,
      timeout: command.timeout,
      env: command.env,
    });
    runnerExitCode = Number.isInteger(result.status) ? result.status : 1;
    const subprocessDiagnostics = [];
    if (result.error) {
      const code = result.error.code ? ` (${result.error.code})` : '';
      subprocessDiagnostics.push(`subprocess error${code}: ${result.error.message}`);
    }
    if (result.signal) subprocessDiagnostics.push(`signal ${result.signal}`);
    if (Number.isInteger(result.status) && result.status !== 0) {
      subprocessDiagnostics.push(`exit status ${result.status}`);
    }
    if (subprocessDiagnostics.length > 0) {
      appendRunnerError(subprocessDiagnostics.join('; '));
    }
  }

  const completedAt = new Date().toISOString();
  const afterIdentity = collectCandidateIdentity(root, v4HeadCommit, v4HeadTree);
  const identityUnchanged =
    runner === 'v3-reference' ||
    beforeIdentity.candidateFingerprintSha256 === afterIdentity.candidateFingerprintSha256;
  if (!identityUnchanged) {
    appendRunnerError('candidate input fingerprint changed while the runner was executing');
  }

  let artifactBytes = null;
  let runnerArtifact = null;
  if (fs.existsSync(runOutputPath)) {
    artifactBytes = fs.readFileSync(runOutputPath);
    try {
      runnerArtifact = JSON.parse(artifactBytes.toString('utf8'));
    } catch (error) {
      appendRunnerError(`runner output is not valid JSON: ${error.message}`);
    }
  } else {
    appendRunnerError(`runner did not write ${config.outputPath}`);
  }

  const scenarios = runnerArtifact ? extractRunnerScenarios(runner, runnerArtifact) : [];
  const hostMatchesArtifact =
    runner === 'v3-reference' || runner === 'v4-headless'
      ? normalizeHost(runnerArtifact?.platform) === host
      : normalizeHost(runnerArtifact?.os) === host;
  if (!hostMatchesArtifact) {
    appendRunnerError('runner artifact host does not match the process host');
  }
  const passed =
    !runnerError &&
    runnerExitCode === 0 &&
    identityUnchanged &&
    scenarios.length > 0 &&
    scenarios.every((scenario) => scenario.status === 'passed');

  if (artifactBytes && archivePath) {
    const fullArchivePath = path.join(root, archivePath);
    fs.mkdirSync(path.dirname(fullArchivePath), { recursive: true });
    fs.writeFileSync(fullArchivePath, artifactBytes);
  }

  const record = {
    runner,
    host,
    status: passed ? 'passed' : 'failed',
    runnerExitCode,
    startedAt,
    completedAt,
    candidateFingerprintSha256:
      runner === 'v3-reference' ? null : artifact.candidateIdentity.candidateFingerprintSha256,
    referenceFingerprintSha256:
      runner === 'v3-reference' ? artifact.reference.v3TaggedSource.sourceFingerprintSha256 : null,
    artifactPath: archivePath,
    artifactSha256: artifactBytes ? sha256(artifactBytes) : null,
    scenarios,
    error: runnerError,
  };

  mergeEvidenceRecord(root, record, expectedIdentity);
  process.stdout.write(
    `Recorded ${runner} ${record.status} evidence (${scenarios.filter((scenario) => scenario.status === 'passed').length}/${scenarios.length} scenarios, ${archivePath || 'no archive'}).\n`
  );
  if (!passed) {
    process.stderr.write(
      `Evidence capture failed for ${runner}: ${runnerError || `runner exited ${runnerExitCode}`}\n`
    );
    process.exitCode = runnerExitCode === 0 ? 1 : runnerExitCode;
  }
}

for (const runner of requestedCaptures) captureEvidence(runner);
withEvidenceLock(`${path.join(root, evidencePath)}.lock`, () => {
  artifact.parityLedger = currentLedgerEvaluation();
  writeJsonAtomically(artifactPath, artifact);
});
const parityLedger = artifact.parityLedger;
process.stdout.write(
  `Wrote ${path.relative(root, artifactPath)}: ${completeness.status}, ${shortcutsV3.definitions.length} v3 shortcuts, ${shortcutsV4.dispatch.length} v4 setting-id dispatch ids, ${parsedControls.controls.length} identified controls, ${gaps.length} gap groups.\n` +
    `Parity ledger: ${parityLedger.completeWorkflowCount}/${parityLedger.workflowCount} workflows complete; ${parityLedger.evidence.validRecords}/${parityLedger.evidence.records} evidence records valid; ${parityLedger.openReasons.length} inventory gate(s) open.\n`
);

if (
  requireComplete &&
  (!completeness.complete || completeness.status !== 'complete' || !parityLedger.complete)
) {
  process.stderr.write(
    `Parity is incomplete: ${gaps.length} static gap groups, ${parityLedger.openWorkflowCount}/${parityLedger.workflowCount} workflow records open, ${parityLedger.evidence.validRecords} valid exact-candidate/reference captures, and ${unverifiedAreas.length} static behavior areas unverified; see ${path.relative(root, artifactPath)}.\n`
  );
  process.exitCode = 1;
}
