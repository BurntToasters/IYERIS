import path from 'node:path';

export const FILE_DROP_BYTES = Object.freeze({
  move: 'move drop source bytes\nwith second line Ω\n',
  copy: 'copy drop source bytes # 15%\n',
  unselected: 'unselected source exact bytes\n',
  nested: 'nested folder payload 東京\n',
  occupied: 'occupied destination bytes must survive decline\n',
  leftSentinel: 'visible fixture file\n',
});

const relativePaths = Object.freeze({
  documents: 'isolated-home/Documents',
  sources: 'isolated-home/Documents/drop-sources',
  destination: 'isolated-home/Documents/drop-destination',
  rightDestination: 'isolated-home/Downloads/drop-destination',
  moveSource: 'isolated-home/Documents/drop-sources/move.txt',
  copySource: 'isolated-home/Documents/drop-sources/copy.txt',
  unselectedSource: 'isolated-home/Documents/drop-sources/unselected.txt',
  nestedSource: 'isolated-home/Documents/drop-sources/nested',
  nestedSourceFile: 'isolated-home/Documents/drop-sources/nested/inside.txt',
});

export function fileDropPaths(fixtureRoot) {
  return Object.fromEntries(
    Object.entries(relativePaths).map(([key, relative]) => [key, path.join(fixtureRoot, relative)])
  );
}

export function fileDropScript(fixtureName, fixtureRoot) {
  const paths = fileDropPaths(fixtureRoot);
  const tap = (t, key) => ({ t, type: 'tap', key });
  const key = (t, name, modifiers = {}) => ({ t, type: 'key', name, ...modifiers });
  let events;
  switch (fixtureName) {
    case 'file-drop-move-folder':
      events = [
        { t: 0.9, drop_files: { paths: [paths.moveSource], key: 'entry-drop-destination' } },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-copy-pane':
      events = [
        { t: 0.7, hold: process.platform === 'darwin' ? 'cmd' : 'ctrl' },
        { t: 0.9, drop_files: { paths: [paths.copySource], key: 'file-list-viewport' } },
        { t: 1.2, hold: '' },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-right-folder':
      events = [
        { t: 0.9, drop_files: { paths: [paths.moveSource], key: 'dual-pane-right-entry-drop-destination' } },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-right-background':
      events = [
        { t: 0.7, hold: process.platform === 'darwin' ? 'cmd' : 'ctrl' },
        { t: 0.9, drop_files: { paths: [paths.copySource], key: 'dual-pane-right-scroll' } },
        { t: 1.2, hold: '' },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-grid-folder':
      events = [
        { t: 0.7, hold: process.platform === 'darwin' ? 'cmd' : 'ctrl' },
        { t: 0.9, drop_files: { paths: [paths.copySource], key: 'entry-drop-destination' } },
        { t: 1.2, hold: '' },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-column-folder':
      events = [
        { t: 0.7, hold: process.platform === 'darwin' ? 'cmd' : 'ctrl' },
        { t: 0.9, drop_files: { paths: [paths.copySource], key: 'column-entry-current-drop-destination' } },
        { t: 1.2, hold: '' },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-move-undo':
      events = [
        { t: 0.9, drop_files: { paths: [paths.moveSource], key: 'entry-drop-destination' } },
        key(4.0, 'z', { cmd: process.platform === 'darwin', ctrl: process.platform !== 'darwin' }),
        { t: 7.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-copy-folder-tree':
      events = [
        { t: 0.9, hold: process.platform === 'darwin' ? 'cmd' : 'ctrl' },
        { t: 1.1, drop_files: { paths: [paths.nestedSource], key: 'entry-drop-destination' } },
        { t: 1.4, hold: '' },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-conflict-decline':
      events = [
        { t: 0.9, drop_files: { paths: [paths.moveSource], key: 'entry-drop-destination' } },
        tap(2.8, 'conflict-cancel'),
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-invalid-target':
      events = [
        { t: 0.9, drop_files: { paths: [paths.copySource], key: 'entry-readme.txt' } },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-missing-source':
      events = [
        {
          t: 0.9,
          drop_files: {
            paths: [path.join(paths.sources, 'missing.txt')],
            key: 'entry-drop-destination',
          },
        },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-self-target':
      events = [
        { t: 0.8, type: 'double-click', key: 'entry-drop-sources' },
        {
          t: 1.8,
          drop_files: { paths: [paths.nestedSource], key: 'entry-nested' },
        },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-same-parent':
      events = [
        { t: 0.8, type: 'double-click', key: 'entry-drop-sources' },
        { t: 1.8, drop_files: { paths: [paths.moveSource], key: 'file-list-viewport' } },
        { t: 5.0, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-spring-load':
      events = [
        { t: 0.9, drag_files: { paths: [paths.copySource], key: 'entry-drop-destination' } },
        { t: 3.0, drag_files: 'leave' },
        { t: 4.2, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-spring-exit':
      events = [
        { t: 0.9, drag_files: { paths: [paths.copySource], key: 'entry-drop-destination' } },
        { t: 1.2, drag_files: 'leave' },
        { t: 4.2, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-outbound-unselected':
      events = [
        { t: 0.8, type: 'double-click', key: 'entry-drop-sources' },
        tap(1.8, 'entry-move.txt'),
        { t: 2.5, type: 'drag', key: 'entry-unselected.txt', dx: 36, dur: 0.3 },
        { t: 4.2, type: 'mark', name: 'done' },
      ];
      break;
    case 'file-drop-outbound-multi':
      events = [
        { t: 0.8, type: 'double-click', key: 'entry-drop-sources' },
        tap(1.8, 'entry-copy.txt'),
        { t: 2.1, hold: process.platform === 'darwin' ? 'cmd' : 'ctrl' },
        tap(2.3, 'entry-move.txt'),
        { t: 2.6, hold: '' },
        { t: 3.0, type: 'drag', key: 'entry-copy.txt', dx: 36, dur: 0.3 },
        { t: 4.8, type: 'mark', name: 'done' },
      ];
      break;
    default:
      throw new Error(`Unknown file drop fixture: ${fixtureName}`);
  }
  return events;
}
