function findKey(node, key) {
  if (node?.key === key) return node;
  for (const child of node?.children ?? []) {
    const match = findKey(child, key);
    if (match) return match;
  }
  return null;
}

function contains(parent, child) {
  if (!Array.isArray(parent) || !Array.isArray(child)) return false;
  const [left, top, width, height] = parent;
  const [x, y, childWidth, childHeight] = child;
  return (
    width > 0 &&
    height > 0 &&
    childWidth > 0 &&
    childHeight > 0 &&
    x >= left - 0.5 &&
    y >= top - 0.5 &&
    x + childWidth <= left + width + 0.5 &&
    y + childHeight <= top + height + 0.5
  );
}

export function checkSearchSnippet(tree, expected) {
  const snippet = tree.elements.find((element) => element.key === 'search-context-0');
  if (expected === null) return snippet ? ['filename result still renders a content snippet'] : [];
  if (snippet?.text !== expected) return ['first result does not render the expected snippet'];
  const result = findKey(tree.accessibility, 'search-result-0');
  if (
    !contains(result?.bounds, snippet.rect) ||
    !contains(tree.accessibility.bounds, result?.bounds)
  ) {
    return ['first result or its matching snippet is clipped'];
  }
  return [];
}

function disabledWithoutClick(root, key, failures) {
  const control = root && findKey(root, key);
  if (!(control?.states ?? []).includes('disabled')) {
    failures.push(`${key} does not expose its disabled state`);
  }
  if ((control?.actions ?? []).includes('click')) {
    failures.push(`${key} exposes a click action while disabled`);
  }
}

function stableEntry(root, key, role, fragments, failures) {
  const entry = root && findKey(root, key);
  if (!entry) {
    failures.push(`missing real ${role} entry ${key}`);
    return;
  }
  if (entry.role !== role) failures.push(`${key} is ${entry.role ?? 'unroled'}, expected ${role}`);
  for (const fragment of fragments) {
    if (!String(entry.name ?? '').includes(fragment)) {
      failures.push(`${key} label does not include ${fragment}`);
    }
  }
}

export function checkShellAppearance(initialTree, gridTree, invalidBookmarkTree) {
  const failures = [];
  const initial = initialTree?.accessibility;
  const grid = gridTree?.accessibility;
  const invalidBookmark = invalidBookmarkTree?.accessibility;
  if (!initial) failures.push('initial list tree has no accessibility root');
  if (!grid) failures.push('grid-switch tree has no accessibility root');
  if (!invalidBookmark) failures.push('invalid-bookmark tree has no accessibility root');

  const sidebar = initial && findKey(initial, 'sidebar-content');
  const header = initial && findKey(initial, 'sidebar-bookmarks-header');
  const bookmark = initial && findKey(initial, 'bookmark-current');
  if (!sidebar) failures.push('sidebar-content is missing');
  if (!header) failures.push('sidebar-bookmarks-header is missing');
  if (!bookmark) failures.push('bookmark-current is missing');
  if (bookmark) {
    if (bookmark.role !== 'button') failures.push('bookmark-current is not a button');
    if (bookmark.name !== 'Bookmark Folder') failures.push('bookmark-current lost its full label');
    if (!contains(header?.bounds, bookmark.bounds)) {
      failures.push('bookmark-current hit area extends outside its header');
    }
    if (!contains(sidebar?.bounds, bookmark.bounds)) {
      failures.push('bookmark-current hit area extends outside sidebar-content');
    }
    if ((bookmark.states ?? []).includes('disabled')) {
      failures.push('bookmark-current is unexpectedly disabled in the initial fixture');
    }
    if (!(bookmark.actions ?? []).includes('click')) {
      failures.push('enabled bookmark-current has no click action');
    }
  }

  for (const key of ['nav-back', 'nav-forward']) {
    disabledWithoutClick(initial, key, failures);
  }
  const moreActions = initial && findKey(initial, 'file-more-actions');
  if (!moreActions) {
    failures.push('More actions disclosure is missing from the primary toolbar');
  } else {
    if ((moreActions.states ?? []).includes('disabled')) {
      failures.push('More actions disclosure is unexpectedly disabled');
    }
    if (!(moreActions.actions ?? []).includes('click')) {
      failures.push('More actions disclosure has no click action');
    }
  }
  if (initial && findKey(initial, 'file-action-overflow')) {
    failures.push('file action overflow is open on initial listing');
  }
  for (const key of ['file-open', 'file-new-folder', 'file-rename', 'file-copy', 'archive-open']) {
    if (initial && findKey(initial, key)) {
      failures.push(`${key} is visible before opening More actions`);
    }
  }
  disabledWithoutClick(invalidBookmark, 'sidebar-bookmark-0', failures);

  stableEntry(initial, 'entry-Project', 'row', ['Project', 'Folder'], failures);
  stableEntry(initial, 'entry-readme.txt', 'row', ['readme.txt', 'TXT file'], failures);
  stableEntry(grid, 'entry-Project', 'grid-cell', ['Project', 'Folder'], failures);
  stableEntry(grid, 'entry-readme.txt', 'grid-cell', ['readme.txt', 'File'], failures);

  return failures;
}

export function checkCompactToolbar(tree, width, height) {
  const failures = [];
  const root = tree?.accessibility;
  if (!root) return ['compact toolbar tree has no accessibility root'];

  const windowBounds = root.bounds;
  if (
    !Array.isArray(windowBounds) ||
    Math.abs(windowBounds[2] - width) > 0.5 ||
    Math.abs(windowBounds[3] - height) > 0.5
  ) {
    failures.push(`window bounds do not match ${width}×${height}`);
  }

  const toolbar = findKey(root, 'browser-toolbar');
  const more = findKey(root, 'file-more-actions');
  const overflow = findKey(root, 'file-action-overflow');
  if (!toolbar) failures.push('browser-toolbar is missing');
  if (!more) failures.push('More actions disclosure is missing');
  if (!overflow) failures.push('expanded overflow actions are missing');
  if (more && !(more.states ?? []).includes('expanded')) {
    failures.push('More actions does not expose its expanded state');
  }
  if (more && !(more.actions ?? []).includes('click')) {
    failures.push('More actions has no activation action');
  }

  const pathControl = root && findKey(root, 'path-control');
  const breadcrumbs = root && findKey(root, 'breadcrumb-bar');
  const addressEdit = root && findKey(root, 'address-edit');
  if (!pathControl?.bounds || !breadcrumbs?.bounds || !addressEdit?.bounds) {
    failures.push('compact breadcrumb path controls are missing');
  }
  if (root && (findKey(root, 'browser-address') || findKey(root, 'nav-go'))) {
    failures.push('editable address mode is visible before the path edit control is used');
  }
  if (addressEdit && !(addressEdit.actions ?? []).includes('click')) {
    failures.push('compact Edit current path control has no activation action');
  }

  const navigationKeys = [
    'nav-back',
    'nav-forward',
    'nav-up',
    'path-control',
    'breadcrumb-bar',
    'address-edit',
    'search-open',
    'command-palette-open',
    'show-hidden',
    'view-list',
    'view-grid',
    'sidebar-toggle',
    'inspector-toggle',
    'file-more-actions',
  ];
  for (const key of navigationKeys) {
    const control = findKey(root, key);
    if (!control?.bounds) {
      failures.push(`${key} has no compact bounds`);
      continue;
    }
    if (!contains(toolbar?.bounds, control.bounds) || !contains(windowBounds, control.bounds)) {
      failures.push(`${key} extends outside its toolbar or window`);
    }
  }

  const actionKeys = [
    'file-open',
    'file-new-folder',
    'file-rename',
    'file-cut',
    'file-copy',
    'file-paste',
    'file-undo',
    'file-redo',
    'archive-open',
    'recovery-open',
    'tools-duplicates',
    'theme-picker',
  ];
  for (const key of actionKeys) {
    const control = findKey(root, key);
    if (!control?.bounds) {
      failures.push(`${key} has no compact bounds`);
      continue;
    }
    if (
      !contains(overflow?.bounds, control.bounds) ||
      !contains(windowBounds, control.bounds)
    ) {
      failures.push(`${key} extends outside the More actions panel or window`);
    }
  }
  return failures;
}

export function checkCompactToolbarAction(tree) {
  const root = tree?.accessibility;
  const failures = [];
  if (!root) return ['overflow action tree has no accessibility root'];
  if (!findKey(root, 'theme-panel')) failures.push('Theme overflow action did not open its panel');
  if (findKey(root, 'file-action-overflow'))
    failures.push('overflow disclosure stayed open after activation');
  if ((findKey(root, 'file-more-actions')?.states ?? []).includes('expanded')) {
    failures.push('More actions remains expanded after activation');
  }
  return failures;
}

export function checkCompactToolbarDismissal(tree) {
  const root = tree?.accessibility;
  const failures = [];
  if (!root) return ['overflow dismissal tree has no accessibility root'];
  if (findKey(root, 'file-action-overflow'))
    failures.push('Escape did not dismiss overflow actions');
  const more = findKey(root, 'file-more-actions');
  if (!more || (more.states ?? []).includes('expanded')) {
    failures.push('More actions did not return to its collapsed state');
  }
  if (!(more?.states ?? []).includes('focused')) {
    failures.push('focus did not return to More actions after Escape');
  }
  return failures;
}
