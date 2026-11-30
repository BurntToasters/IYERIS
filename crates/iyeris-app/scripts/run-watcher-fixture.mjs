import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import process from 'node:process';
import { clearTimeout, setTimeout } from 'node:timers';
import { setTimeout as delay } from 'node:timers/promises';
import { fileURLToPath } from 'node:url';
import { createKnownPreviewPng } from './preview-fixture-images.mjs';
import { ARCHIVE_PREVIEW_WATCH_AFTER, createStoredZip } from './archive-preview-fixtures.mjs';

const scriptDir = path.dirname(fileURLToPath(import.meta.url));
const workspaceRoot = path.resolve(scriptDir, '../../..');
const [
  appArgument,
  fixtureRootArgument,
  treeArgument,
  mutation = 'sibling',
  pngArgument = '',
  sizeArgument = '',
  auditArgument = '',
] = process.argv.slice(2);

function validatedDocumentsDirectory(fixtureRoot) {
  const root = path.resolve(fixtureRoot);
  const rootStats = fs.lstatSync(root);
  if (!rootStats.isDirectory() || rootStats.isSymbolicLink()) {
    throw new Error('Fixture root must be a real directory');
  }
  let current = root;
  for (const segment of ['isolated-home', 'Documents']) {
    current = path.join(current, segment);
    const stats = fs.lstatSync(current);
    if (!stats.isDirectory() || stats.isSymbolicLink()) {
      throw new Error(`Fixture child must be a real directory: ${segment}`);
    }
  }
  const realRoot = fs.realpathSync(root);
  const realDocuments = fs.realpathSync(current);
  const relative = path.relative(realRoot, realDocuments);
  if (
    !relative ||
    relative === '..' ||
    relative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relative)
  ) {
    throw new Error('Fixture Documents directory must remain below its explicit root');
  }
  return realDocuments;
}

function validatedDownloadsDirectory(fixtureRoot) {
  const root = path.resolve(fixtureRoot);
  const rootStats = fs.lstatSync(root);
  if (!rootStats.isDirectory() || rootStats.isSymbolicLink()) {
    throw new Error('Fixture root must be a real directory');
  }
  let current = root;
  for (const segment of ['isolated-home', 'Downloads']) {
    current = path.join(current, segment);
    const stats = fs.lstatSync(current);
    if (!stats.isDirectory() || stats.isSymbolicLink()) {
      throw new Error(`Fixture child must be a real directory: ${segment}`);
    }
  }
  const relative = path.relative(fs.realpathSync(root), fs.realpathSync(current));
  if (
    !relative ||
    relative === '..' ||
    relative.startsWith(`..${path.sep}`) ||
    path.isAbsolute(relative)
  ) {
    throw new Error('Fixture Downloads directory must remain below its explicit root');
  }
  return fs.realpathSync(current);
}

function snapshotPreviewFolders(fixtureRoot) {
  return {
    documents: snapshotFixtureTree(validatedDocumentsDirectory(fixtureRoot)),
    downloads: snapshotFixtureTree(validatedDownloadsDirectory(fixtureRoot)),
  };
}

function snapshotFixtureTree(directory) {
  const entries = [];
  const visit = (absolutePath, relativePath) => {
    const stats = fs.lstatSync(absolutePath);
    if (stats.isSymbolicLink()) {
      entries.push({ path: relativePath, type: 'symlink', target: fs.readlinkSync(absolutePath) });
      return;
    }
    if (stats.isDirectory()) {
      entries.push({ path: relativePath, type: 'directory' });
      for (const name of fs.readdirSync(absolutePath).sort()) {
        visit(path.join(absolutePath, name), path.posix.join(relativePath, name));
      }
      return;
    }
    if (stats.isFile()) {
      const bytes = fs.readFileSync(absolutePath);
      entries.push({
        path: relativePath,
        type: 'file',
        bytes: bytes.length,
        sha256: createHash('sha256').update(bytes).digest('hex'),
      });
      return;
    }
    entries.push({ path: relativePath, type: 'other' });
  };
  visit(directory, '.');
  return entries;
}

function mutateFixtureFile(fixtureRoot) {
  const documents = validatedDocumentsDirectory(fixtureRoot);
  if (mutation === 'right-preview-replace') {
    const downloads = validatedDownloadsDirectory(fixtureRoot);
    const target = path.join(downloads, 'download.txt');
    const contents = Buffer.from('right pane has replacement bytes\n');
    fs.writeFileSync(target, contents);
    return {
      path: 'isolated-home/Downloads/download.txt',
      bytes: contents.length,
      sha256: createHash('sha256').update(contents).digest('hex'),
    };
  }
  if (mutation === 'tab-scroll-late-sibling') {
    const name = 'watch-00030-late.txt';
    const contents = Buffer.from('created after the visible list was scrolled\n');
    fs.writeFileSync(path.join(documents, name), contents, { flag: 'wx' });
    return {
      path: name,
      bytes: contents.length,
      sha256: createHash('sha256').update(contents).digest('hex'),
    };
  }
  if (mutation === 'sibling') {
    fs.writeFileSync(
      path.join(documents, 'watcher-external.txt'),
      'created outside the app after watcher-ready\n',
      { flag: 'wx' }
    );
    return;
  }
  if (mutation === 'image-replace') {
    const target = path.join(documents, 'preview-image-known.png');
    const bytes = createKnownPreviewPng(80, 160, {
      topLeft: [255, 128, 0, 255],
      topRight: [128, 0, 255, 255],
      bottomLeft: [0, 255, 255, 255],
      bottomRight: [255, 255, 255, 255],
    });
    fs.writeFileSync(target, bytes);
    return {
      path: 'preview-image-known.png',
      bytes: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    };
  }
  if (mutation === 'archive-replace') {
    const target = path.join(documents, 'Watch.zip');
    const bytes = createStoredZip(ARCHIVE_PREVIEW_WATCH_AFTER);
    fs.writeFileSync(target, bytes);
    return {
      path: 'Watch.zip',
      bytes: bytes.length,
      sha256: createHash('sha256').update(bytes).digest('hex'),
    };
  }
  const selectedPath = path.join(documents, 'readme.txt');
  if (mutation === 'replace') {
    const metadata = fs.statSync(selectedPath);
    fs.writeFileSync(selectedPath, 'readme has new bytes\n');
    fs.utimesSync(selectedPath, metadata.atime, metadata.mtime);
    return;
  }
  if (mutation === 'remove') {
    fs.rmSync(selectedPath);
    return;
  }
  if (mutation === 'unsuitable') {
    fs.rmSync(selectedPath);
    fs.mkdirSync(selectedPath);
    return;
  }
  if (mutation === 'fifo' || mutation === 'fifo-dismiss') {
    fs.rmSync(selectedPath);
    const result = spawnSync('mkfifo', [selectedPath], { stdio: 'ignore' });
    if (result.error || result.status !== 0) {
      throw new Error(
        `Could not create non-regular preview fixture: ${result.error ?? result.status}`
      );
    }
    return;
  }
  throw new Error(`Unsupported watcher fixture mutation: ${mutation}`);
}

async function run() {
  if (!appArgument || !fixtureRootArgument || !treeArgument) {
    throw new Error('Expected app binary, fixture root, and tree output paths');
  }
  const appPath = path.resolve(appArgument);
  const fixtureRoot = path.resolve(fixtureRootArgument);
  const treePath = path.resolve(treeArgument);
  const documents = validatedDocumentsDirectory(fixtureRoot);
  const fixtureBefore = snapshotFixtureTree(documents);
  const rightPreviewBefore =
    mutation === 'right-preview-replace' ? snapshotPreviewFolders(fixtureRoot) : null;
  const rightPreviewReceipt = {
    readyMarker: false,
    unchangedBeforeMutation: false,
    mutation: null,
  };
  const imageReceipt = { readyMarker: false, openMarker: false, mutation: null };
  const archiveReceipt = {
    readyMarker: false,
    openMarker: false,
    unchangedBeforeMutation: false,
    mutation: null,
  };
  const scrollReceipt = { readyMarker: false, readyAt: null, mutation: null, mutationAt: null };
  const scriptName =
    mutation === 'tab-scroll-late-sibling'
      ? 'browser-tab-scroll-watcher.json'
      : mutation === 'image-replace'
      ? 'watcher-image-preview.json'
      : mutation === 'archive-replace'
        ? 'watcher-archive-preview.json'
      : mutation === 'right-preview-replace'
        ? 'watcher-right-preview.json'
      : mutation === 'fifo'
      ? 'watcher-fifo-preview.json'
      : mutation === 'fifo-dismiss'
        ? 'watcher-fifo-preview-dismiss.json'
        : 'watcher-preview.json';
  const scriptPath = path.join(scriptDir, scriptName);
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
      '--iyeris-fixture-watch',
      '--iyeris-fixture-root',
      fixtureRoot,
    ];
  if (pngArgument) {
    if (!sizeArgument) throw new Error('Watcher PNG capture needs a viewport size');
    appArgs.push('--size', sizeArgument, '--snap', path.resolve(pngArgument));
  }
  const child = spawn(
    appPath,
    appArgs,
    {
      cwd: workspaceRoot,
      env: process.env,
      shell: false,
      windowsHide: true,
      stdio: ['ignore', 'pipe', 'pipe'],
    }
  );

  let stdout = '';
  let stderr = '';
  let ready = false;
  let writeError = null;
  let timedOut = false;
  let archiveMutationStarted = false;
  const maybeApplyArchiveMutation = async () => {
    if (!ready || !archiveReceipt.openMarker || archiveMutationStarted) return;
    archiveMutationStarted = true;
    try {
      archiveReceipt.unchangedBeforeMutation =
        JSON.stringify(snapshotFixtureTree(documents)) === JSON.stringify(fixtureBefore);
      if (!archiveReceipt.unchangedBeforeMutation) {
        throw new Error('Archive preview changed fixture files before the watcher replacement');
      }
      await delay(250);
      if (child.exitCode !== null) return;
      archiveReceipt.mutation = mutateFixtureFile(fixtureRoot);
    } catch (error) {
      writeError = error;
      child.kill('SIGTERM');
    }
  };
  const timeout = setTimeout(() => {
    timedOut = true;
    child.kill('SIGTERM');
  }, 60_000);
  child.stdout.setEncoding('utf8');
  child.stderr.setEncoding('utf8');
  child.stdout.on('data', (chunk) => {
    stdout += chunk;
    if (mutation === 'archive-replace' && stdout.includes('rune-mark archive-preview-open ')) {
      archiveReceipt.openMarker = true;
      void maybeApplyArchiveMutation();
    }
    if (mutation === 'image-replace' && stdout.includes('rune-mark preview-image-open ')) {
      imageReceipt.openMarker = true;
    }
    if (!ready && stdout.includes('rune-mark watcher-ready ')) {
      ready = true;
      if (mutation === 'tab-scroll-late-sibling') {
        scrollReceipt.readyMarker = true;
        scrollReceipt.readyAt = new Date().toISOString();
      }
      if (mutation === 'archive-replace') {
        archiveReceipt.readyMarker = true;
        void maybeApplyArchiveMutation();
      } else {
        void (async () => {
          try {
        if (mutation === 'right-preview-replace') {
          rightPreviewReceipt.readyMarker = true;
          rightPreviewReceipt.unchangedBeforeMutation =
            JSON.stringify(snapshotPreviewFolders(fixtureRoot)) === JSON.stringify(rightPreviewBefore);
          if (!rightPreviewReceipt.unchangedBeforeMutation) {
            throw new Error('Preview changed its private folders before the right-pane watcher write');
          }
        }
        imageReceipt.readyMarker = true;
        if (mutation === 'image-replace') {
          const unchangedBeforeMutation =
            JSON.stringify(snapshotFixtureTree(documents)) === JSON.stringify(fixtureBefore);
          imageReceipt.unchangedBeforeMutation = unchangedBeforeMutation;
          if (!imageReceipt.openMarker) {
            throw new Error('Image replacement marker arrived before the preview-open barrier');
          }
          if (!unchangedBeforeMutation) {
            throw new Error('Preview changed fixture files before the watcher replacement');
          }
        }
        if (mutation === 'tab-scroll-late-sibling') await delay(1600);
        if (child.exitCode !== null) return;
        const receipt = mutateFixtureFile(fixtureRoot);
        if (mutation === 'tab-scroll-late-sibling') {
          scrollReceipt.mutation = receipt;
          scrollReceipt.mutationAt = new Date().toISOString();
        } else if (mutation === 'right-preview-replace') {
          rightPreviewReceipt.mutation = receipt;
        } else {
          imageReceipt.mutation = receipt;
        }
          } catch (error) {
            writeError = error;
            child.kill('SIGTERM');
          }
        })();
      }
    }
  });
  child.stderr.on('data', (chunk) => {
    stderr += chunk;
  });

  const result = await new Promise((resolve, reject) => {
    child.once('error', reject);
    child.once('close', (code, signal) => resolve({ code, signal }));
  }).finally(() => clearTimeout(timeout));

  process.stdout.write(stdout);
  process.stderr.write(stderr);
  if (mutation === 'tab-scroll-late-sibling') {
    let tree = null;
    try {
      tree = JSON.parse(fs.readFileSync(treePath, 'utf8'));
    } catch {}
    const findKey = (node, key) => {
      if (node?.key === key) return node;
      for (const child of node?.children ?? []) {
        const found = findKey(child, key);
        if (found) return found;
      }
      return null;
    };
    const target = path.join(documents, scrollReceipt.mutation?.path ?? 'watch-00030-late.txt');
    const addedEntry = findKey(tree?.accessibility, 'entry-watch-00030-late.txt');
    const viewport = findKey(tree?.accessibility, 'file-list-viewport');
    const audit = {
      schema: 1,
      ok:
        scrollReceipt.readyMarker &&
        Boolean(scrollReceipt.mutation) &&
        fs.existsSync(target) &&
        Boolean(addedEntry),
      fixtureRoot,
      watcherReady: scrollReceipt.readyMarker,
      readyAt: scrollReceipt.readyAt,
      mutationAt: scrollReceipt.mutationAt,
      mutation: scrollReceipt.mutation,
      fileExistsAfterApp: fs.existsSync(target),
      visibleEntryInNativeTree: Boolean(addedEntry),
      viewportScroll: viewport?.scroll ?? null,
      appStdoutTail: stdout.slice(-4000),
      appStderrTail: stderr.slice(-4000),
    };
    if (auditArgument) {
      const auditPath = path.resolve(auditArgument);
      fs.mkdirSync(path.dirname(auditPath), { recursive: true });
      fs.writeFileSync(auditPath, `${JSON.stringify(audit, null, 2)}\n`);
    }
  }
  if (mutation === 'image-replace') {
    const after = snapshotFixtureTree(documents);
    const targetPath = 'preview-image-known.png';
    const beforeTarget = fixtureBefore.find((entry) => entry.path === targetPath);
    const afterTarget = after.find((entry) => entry.path === targetPath);
    const expectedTarget = imageReceipt.mutation;
    const expectedAfter = fixtureBefore.map((entry) =>
      entry.path === targetPath && expectedTarget
        ? { ...entry, bytes: expectedTarget.bytes, sha256: expectedTarget.sha256 }
        : entry
    );
    const onlyExpectedFileChanged = JSON.stringify(after) === JSON.stringify(expectedAfter);
    const targetChanged =
      Boolean(beforeTarget && afterTarget && expectedTarget) &&
      beforeTarget.sha256 !== expectedTarget.sha256 &&
      afterTarget.sha256 === expectedTarget.sha256 &&
      afterTarget.bytes === expectedTarget.bytes;
    const audit = {
      schema: 1,
      ok:
        imageReceipt.readyMarker &&
        imageReceipt.openMarker &&
        imageReceipt.unchangedBeforeMutation &&
        onlyExpectedFileChanged &&
        targetChanged,
      barriers: {
        previewImageOpen: imageReceipt.openMarker,
        watcherReady: imageReceipt.readyMarker,
        fixtureUnchangedBeforeMutation: imageReceipt.unchangedBeforeMutation,
      },
      expected: { path: targetPath, bytes: expectedTarget?.bytes ?? null, sha256: expectedTarget?.sha256 ?? null },
      observed: { bytes: afterTarget?.bytes ?? null, sha256: afterTarget?.sha256 ?? null },
      onlyExpectedFileChanged,
      filesBefore: fixtureBefore,
      filesAfter: after,
    };
    if (auditArgument) {
      const auditPath = path.resolve(auditArgument);
      fs.mkdirSync(path.dirname(auditPath), { recursive: true });
      fs.writeFileSync(auditPath, `${JSON.stringify(audit, null, 2)}\n`);
    }
    if (!audit.ok && !writeError) {
      writeError = new Error(`Image watcher fixture audit failed: ${JSON.stringify(audit)}`);
    }
  }
  if (mutation === 'right-preview-replace') {
    const after = snapshotPreviewFolders(fixtureRoot);
    const expectedTarget = rightPreviewReceipt.mutation;
    const expectedAfter = {
      documents: rightPreviewBefore.documents,
      downloads: rightPreviewBefore.downloads.map((entry) =>
        entry.path === 'download.txt' && expectedTarget
          ? { ...entry, bytes: expectedTarget.bytes, sha256: expectedTarget.sha256 }
          : entry
      ),
    };
    const onlyExpectedFileChanged = JSON.stringify(after) === JSON.stringify(expectedAfter);
    const beforeTarget = rightPreviewBefore.downloads.find((entry) => entry.path === 'download.txt');
    const afterTarget = after.downloads.find((entry) => entry.path === 'download.txt');
    const targetChanged =
      Boolean(beforeTarget && afterTarget && expectedTarget) &&
      beforeTarget.sha256 !== expectedTarget.sha256 &&
      afterTarget.sha256 === expectedTarget.sha256 &&
      afterTarget.bytes === expectedTarget.bytes;
    const audit = {
      schema: 1,
      ok:
        rightPreviewReceipt.readyMarker &&
        rightPreviewReceipt.unchangedBeforeMutation &&
        Boolean(rightPreviewReceipt.mutation) &&
        onlyExpectedFileChanged &&
        targetChanged,
      barriers: {
        previewOpenedBeforeMutation: rightPreviewReceipt.readyMarker,
        fixtureFoldersUnchangedBeforeMutation: rightPreviewReceipt.unchangedBeforeMutation,
      },
      expected: {
        path: expectedTarget?.path ?? null,
        bytes: expectedTarget?.bytes ?? null,
        sha256: expectedTarget?.sha256 ?? null,
      },
      observed: { bytes: afterTarget?.bytes ?? null, sha256: afterTarget?.sha256 ?? null },
      onlyExpectedFileChanged,
      foldersBefore: rightPreviewBefore,
      foldersAfter: after,
    };
    if (auditArgument) {
      const auditPath = path.resolve(auditArgument);
      fs.mkdirSync(path.dirname(auditPath), { recursive: true });
      fs.writeFileSync(auditPath, `${JSON.stringify(audit, null, 2)}\n`);
    }
    if (!audit.ok && !writeError) {
      writeError = new Error(`Right-pane Preview watcher fixture audit failed: ${JSON.stringify(audit)}`);
    }
  }
  if (mutation === 'archive-replace') {
    const after = snapshotFixtureTree(documents);
    const targetPath = 'Watch.zip';
    const beforeTarget = fixtureBefore.find((entry) => entry.path === targetPath);
    const afterTarget = after.find((entry) => entry.path === targetPath);
    const expectedTarget = archiveReceipt.mutation;
    const expectedAfter = fixtureBefore.map((entry) =>
      entry.path === targetPath && expectedTarget
        ? { ...entry, bytes: expectedTarget.bytes, sha256: expectedTarget.sha256 }
        : entry
    );
    const onlyExpectedFileChanged = JSON.stringify(after) === JSON.stringify(expectedAfter);
    const targetChanged =
      Boolean(beforeTarget && afterTarget && expectedTarget) &&
      beforeTarget.sha256 !== expectedTarget.sha256 &&
      afterTarget.sha256 === expectedTarget.sha256 &&
      afterTarget.bytes === expectedTarget.bytes;
    let tree = null;
    try {
      tree = JSON.parse(fs.readFileSync(treePath, 'utf8'));
    } catch {}
    const findKey = (node, key) => {
      if (node?.key === key) return node;
      for (const child of node?.children ?? []) {
        const found = findKey(child, key);
        if (found) return found;
      }
      return null;
    };
    const firstEntry = findKey(tree?.accessibility, 'archive-preview-entry-0');
    const summary = findKey(tree?.accessibility, 'archive-preview-summary');
    const refreshedPreview =
      String(firstEntry?.name ?? '').includes('after-refresh.txt') &&
      !String(firstEntry?.name ?? '').includes('before-refresh.txt') &&
      String(summary?.name ?? '').includes(
        `total listed size ${Buffer.byteLength('after watcher refresh Ω\n')} B.`
      );
    const audit = {
      schema: 1,
      ok:
        archiveReceipt.readyMarker &&
        archiveReceipt.openMarker &&
        archiveReceipt.unchangedBeforeMutation &&
        Boolean(archiveReceipt.mutation) &&
        onlyExpectedFileChanged &&
        targetChanged &&
        refreshedPreview,
      barriers: {
        watcherReady: archiveReceipt.readyMarker,
        initialArchivePreview: archiveReceipt.openMarker,
        fixtureUnchangedBeforeMutation: archiveReceipt.unchangedBeforeMutation,
      },
      expected: {
        path: targetPath,
        bytes: expectedTarget?.bytes ?? null,
        sha256: expectedTarget?.sha256 ?? null,
      },
      observed: { bytes: afterTarget?.bytes ?? null, sha256: afterTarget?.sha256 ?? null },
      onlyExpectedFileChanged,
      refreshedPreview,
      refreshedEntry: firstEntry?.name ?? null,
      refreshedSummary: summary?.name ?? null,
      filesBefore: fixtureBefore,
      filesAfter: after,
    };
    if (auditArgument) {
      const auditPath = path.resolve(auditArgument);
      fs.mkdirSync(path.dirname(auditPath), { recursive: true });
      fs.writeFileSync(auditPath, `${JSON.stringify(audit, null, 2)}\n`);
    }
    if (!audit.ok && !writeError) {
      writeError = new Error(`Archive watcher fixture audit failed: ${JSON.stringify(audit)}`);
    }
  }
  if (writeError) throw writeError;
  if (timedOut) throw new Error('Watcher fixture timed out before the app finished');
  if (!ready) throw new Error('App exited without the watcher-ready barrier');
  if (result.code !== 0) {
    throw new Error(`App exited with ${result.code ?? result.signal} during watcher fixture`);
  }
}

run().catch((error) => {
  process.stderr.write(`${error.message}\n`);
  process.exitCode = 1;
});
