#!/usr/bin/env node

import fs from 'node:fs';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { isDirectExecution } from './direct-execution.js';

const repoRoot = path.dirname(path.dirname(fileURLToPath(import.meta.url)));

function sectionVersionFromToml(toml, sectionName, label) {
  const sectionStart = toml.search(
    new RegExp(`^\\[${sectionName.replace(/\./gu, '\\.')}\\]\\s*$`, 'mu')
  );
  if (sectionStart < 0) throw new Error(`Could not read ${label} ${sectionName} section`);
  const headerEnd = toml.indexOf('\n', sectionStart);
  const afterHeader = headerEnd < 0 ? toml.length : headerEnd + 1;
  const nextSectionOffset = toml.slice(afterHeader).search(/^\[/mu);
  const section = toml.slice(
    afterHeader,
    nextSectionOffset < 0 ? undefined : afterHeader + nextSectionOffset
  );
  const version = section?.match(/^version\s*=\s*"([^"]+)"\s*$/mu)?.[1];
  if (!version) throw new Error(`Could not read ${label} ${sectionName} version`);
  return version;
}

function packageVersionFromToml(toml, label) {
  return sectionVersionFromToml(toml, 'package', label);
}

// Failure inventory for the root workspace version:
// - v3 checkouts have no root Cargo.toml, which must skip this check entirely;
// - an existing workspace manifest without a readable version must fail closed;
// - a v4 workspace ahead of the app version passes (4.0.0-alpha.0 > 3.1.0);
// - a workspace behind the app version fails, so a release cannot ship stale code;
// - prerelease ordering must follow semver, so 4.0.0-alpha.0 < 4.0.0.
const SEMVER_PATTERN =
  /^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-((?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*))?(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$/u;

function parseSemver(value) {
  const match = String(value).trim().match(SEMVER_PATTERN);
  if (!match) return null;
  return {
    core: [Number(match[1]), Number(match[2]), Number(match[3])],
    prerelease: match[4] ? match[4].split('.') : [],
  };
}

function compareSemver(left, right) {
  for (let index = 0; index < 3; index += 1) {
    if (left.core[index] !== right.core[index]) {
      return left.core[index] > right.core[index] ? 1 : -1;
    }
  }
  if (left.prerelease.length === 0 && right.prerelease.length === 0) return 0;
  if (left.prerelease.length === 0) return 1;
  if (right.prerelease.length === 0) return -1;
  const length = Math.max(left.prerelease.length, right.prerelease.length);
  for (let index = 0; index < length; index += 1) {
    const a = left.prerelease[index];
    const b = right.prerelease[index];
    if (a === undefined) return -1;
    if (b === undefined) return 1;
    if (a === b) continue;
    const aNumeric = /^\d+$/u.test(a);
    const bNumeric = /^\d+$/u.test(b);
    if (aNumeric && bNumeric) return Number(a) > Number(b) ? 1 : -1;
    if (aNumeric) return -1;
    if (bNumeric) return 1;
    return a > b ? 1 : -1;
  }
  return 0;
}

function readWorkspaceVersion(root) {
  const workspaceTomlPath = path.join(root, 'Cargo.toml');
  if (!fs.existsSync(workspaceTomlPath)) return null;
  const workspaceToml = fs.readFileSync(workspaceTomlPath, 'utf8');
  return sectionVersionFromToml(workspaceToml, 'workspace.package', 'root Cargo.toml');
}

function workspaceVersionProblem(appVersion, workspaceVersion) {
  const app = parseSemver(appVersion);
  if (!app) throw new Error(`package.json version is not valid semver: ${appVersion}`);
  const workspace = parseSemver(workspaceVersion);
  if (!workspace) {
    return `- root Cargo.toml workspace.package: ${workspaceVersion} is not valid semver`;
  }
  if (compareSemver(workspace, app) < 0) {
    return `- root Cargo.toml workspace.package: ${workspaceVersion} is lower than package.json ${appVersion}`;
  }
  return null;
}

function appVersionFromCargoLock(lock, packageName = 'iyeris') {
  const blocks = lock.split(/^\[\[package\]\]\s*$/mu).slice(1);
  for (const block of blocks) {
    const name = block.match(/^name\s*=\s*"([^"]+)"\s*$/mu)?.[1];
    if (name === packageName) {
      const version = block.match(/^version\s*=\s*"([^"]+)"\s*$/mu)?.[1];
      if (version) return version;
    }
  }
  throw new Error(`Could not read Cargo.lock package ${packageName}`);
}

function topAppStreamVersion(xml) {
  const releases = xml.match(/<releases>([\s\S]*?)<\/releases>/u)?.[1];
  const version = releases?.match(/<release\b[^>]*\bversion="([^"]+)"/u)?.[1];
  if (!version) throw new Error('Could not read top AppStream release version');
  return version;
}

export function readVersionSources(root = repoRoot) {
  const packageJson = JSON.parse(fs.readFileSync(path.join(root, 'package.json'), 'utf8'));
  const packageLock = JSON.parse(fs.readFileSync(path.join(root, 'package-lock.json'), 'utf8'));
  const cargoToml = fs.readFileSync(path.join(root, 'src-tauri', 'Cargo.toml'), 'utf8');
  const cargoLock = fs.readFileSync(path.join(root, 'src-tauri', 'Cargo.lock'), 'utf8');
  const tauriConfig = JSON.parse(
    fs.readFileSync(path.join(root, 'src-tauri', 'tauri.conf.json'), 'utf8')
  );
  const metainfo = fs.readFileSync(path.join(root, 'run.rosie.iyeris.metainfo.xml'), 'utf8');
  return {
    'package.json': packageJson.version,
    'package-lock.json top-level': packageLock.version,
    'package-lock.json root package': packageLock.packages?.['']?.version,
    'Cargo.toml': packageVersionFromToml(cargoToml, 'Cargo.toml'),
    'Cargo.lock': appVersionFromCargoLock(cargoLock),
    'tauri.conf.json': tauriConfig.version,
    'AppStream top release': topAppStreamVersion(metainfo),
  };
}

export function findVersionMismatches(sources) {
  const expected = sources['package.json'];
  if (typeof expected !== 'string' || !expected) throw new Error('package.json version missing');
  return Object.entries(sources)
    .filter(([, version]) => version !== expected)
    .map(([label, version]) => ({ label, expected, actual: version }));
}

export function checkVersionConsistency(root = repoRoot) {
  const sources = readVersionSources(root);
  const mismatches = findVersionMismatches(sources);
  const workspaceVersion = readWorkspaceVersion(root);
  const workspaceProblem =
    workspaceVersion === null
      ? null
      : workspaceVersionProblem(sources['package.json'], workspaceVersion);
  if (mismatches.length > 0 || workspaceProblem !== null) {
    const details = mismatches.map(
      ({ label, expected, actual }) => `- ${label}: ${actual ?? '<missing>'} (expected ${expected})`
    );
    if (workspaceProblem !== null) details.push(workspaceProblem);
    throw new Error(`Version mismatch:\n${details.join('\n')}`);
  }
  return sources['package.json'];
}

if (isDirectExecution(import.meta.url)) {
  try {
    console.log(`Version sources consistent: ${checkVersionConsistency()}`);
  } catch (error) {
    console.error(error?.message || error);
    process.exitCode = 1;
  }
}
