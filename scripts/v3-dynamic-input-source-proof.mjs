import ts from 'typescript';

const HOME_ACTIONS = new Set([
  'userhome',
  'desktop',
  'documents',
  'downloads',
  'music',
  'videos',
  'browse',
  'trash',
]);
const FILE_OPERATION_COMMANDS = new Set([
  'copy_items',
  'move_items',
  'elevated_copy_batch',
  'elevated_move_batch',
]);

function parse(source, fileName) {
  const sourceFile = ts.createSourceFile(fileName, source, ts.ScriptTarget.Latest, true);
  return sourceFile.parseDiagnostics.length === 0 ? sourceFile : null;
}

function visit(node, callback) {
  callback(node);
  node.forEachChild((child) => visit(child, callback));
}

function identifier(node, name) {
  return Boolean(node && ts.isIdentifier(node) && node.text === name);
}

function nameOf(node) {
  if (!node) return null;
  if (ts.isIdentifier(node) || ts.isStringLiteralLike(node)) return node.text;
  return null;
}

function property(node, receiverName, propertyName) {
  return Boolean(
    node &&
    ts.isPropertyAccessExpression(node) &&
    identifier(node.expression, receiverName) &&
    node.name.text === propertyName
  );
}

function unparenthesize(node) {
  let current = node;
  while (current && ts.isParenthesizedExpression(current)) current = current.expression;
  return current;
}

function callProperty(node, propertyName, receiverName) {
  return Boolean(
    node &&
    ts.isCallExpression(node) &&
    ts.isPropertyAccessExpression(node.expression) &&
    node.expression.name.text === propertyName &&
    (!receiverName || identifier(node.expression.expression, receiverName))
  );
}

function arrowParameter(node, name) {
  return Boolean(
    node &&
    ts.isArrowFunction(node) &&
    node.parameters.length === 1 &&
    identifier(node.parameters[0].name, name)
  );
}

function topLevelVariable(sourceFile, name) {
  for (const statement of sourceFile.statements) {
    if (!ts.isVariableStatement(statement)) continue;
    const declaration = statement.declarationList.declarations.find((entry) =>
      identifier(entry.name, name)
    );
    if (declaration) return declaration;
  }
  return null;
}

function findVariable(node, name) {
  let found = null;
  visit(node, (child) => {
    if (!found && ts.isVariableDeclaration(child) && identifier(child.name, name)) {
      found = child;
    }
  });
  return found;
}

function findFunction(node, name) {
  let found = null;
  visit(node, (child) => {
    if (!found && ts.isFunctionDeclaration(child) && child.name?.text === name) {
      found = child;
    }
  });
  return found;
}

function catalogValues(sourceFile) {
  const declaration = topLevelVariable(sourceFile, 'HOME_QUICK_ACCESS_ITEMS');
  const statement = declaration?.parent?.parent;
  const initializer = declaration?.initializer;
  if (
    !declaration ||
    !statement ||
    !ts.isVariableStatement(statement) ||
    !statement.modifiers?.some((modifier) => modifier.kind === ts.SyntaxKind.ExportKeyword) ||
    !initializer ||
    !ts.isArrayLiteralExpression(initializer) ||
    initializer.elements.length === 0
  ) {
    return null;
  }
  const values = [];
  for (const element of initializer.elements) {
    if (!ts.isObjectLiteralExpression(element)) return null;
    const actions = element.properties.filter(
      (entry) => ts.isPropertyAssignment(entry) && nameOf(entry.name) === 'action'
    );
    if (
      actions.length !== 1 ||
      !ts.isPropertyAssignment(actions[0]) ||
      !ts.isStringLiteralLike(actions[0].initializer)
    ) {
      return null;
    }
    values.push(actions[0].initializer.text);
  }
  const unique = new Set(values);
  return unique.size === HOME_ACTIONS.size && [...HOME_ACTIONS].every((value) => unique.has(value))
    ? values
    : null;
}

function isCatalogMap(declaration, catalogName) {
  const initializer = declaration?.initializer;
  if (
    !initializer ||
    !ts.isNewExpression(initializer) ||
    !identifier(initializer.expression, 'Map') ||
    initializer.arguments?.length !== 1
  ) {
    return false;
  }
  const mapCall = initializer.arguments[0];
  if (
    !callProperty(mapCall, 'map', catalogName) ||
    mapCall.arguments.length !== 1 ||
    !arrowParameter(mapCall.arguments[0], 'item') ||
    !ts.isArrayLiteralExpression(mapCall.arguments[0].body)
  ) {
    return false;
  }
  const pair = mapCall.arguments[0].body.elements;
  return Boolean(
    pair.length === 2 && property(pair[0], 'item', 'action') && identifier(pair[1], 'item')
  );
}

function isNegatedItemPredicate(node) {
  if (!arrowParameter(node, 'item') || !ts.isPrefixUnaryExpression(node.body)) return false;
  return Boolean(
    node.body.operator === ts.SyntaxKind.ExclamationToken &&
    ts.isPrefixUnaryExpression(node.body.operand) &&
    node.body.operand.operator === ts.SyntaxKind.ExclamationToken &&
    identifier(node.body.operand.operand, 'item')
  );
}

function isSettingsOrderedCatalog(initializer) {
  if (
    !callProperty(initializer, 'filter') ||
    initializer.arguments.length !== 1 ||
    !isNegatedItemPredicate(initializer.arguments[0])
  ) {
    return false;
  }
  const mapCall = initializer.expression.expression;
  if (
    !callProperty(mapCall, 'map') ||
    mapCall.arguments.length !== 1 ||
    !arrowParameter(mapCall.arguments[0], 'action')
  ) {
    return false;
  }
  const lookup = mapCall.arguments[0].body;
  if (
    !callProperty(lookup, 'get', 'itemsByAction') ||
    lookup.arguments.length !== 1 ||
    !identifier(lookup.arguments[0], 'action')
  ) {
    return false;
  }
  const order = unparenthesize(mapCall.expression.expression);
  return Boolean(
    ts.isBinaryExpression(order) &&
    order.operatorToken.kind === ts.SyntaxKind.BarBarToken &&
    ts.isElementAccessExpression(order.left) &&
    identifier(order.left.expression, 'tempHomeSettings') &&
    identifier(order.left.argumentExpression, 'orderKey') &&
    ts.isArrayLiteralExpression(order.right) &&
    order.right.elements.length === 0
  );
}

function isHomeActionTemplate(node) {
  return Boolean(
    node &&
    ts.isTemplateExpression(node) &&
    node.getText().includes('data-action=') &&
    node.templateSpans.some((span) => property(span.expression, 'item', 'action'))
  );
}

function homeRendererProof(sourceFile) {
  const renderer = findFunction(sourceFile, 'renderReorderableOptions');
  const itemMap = topLevelVariable(sourceFile, 'HOME_QUICK_ACCESS_ITEMS_BY_ACTION');
  if (!renderer || !isCatalogMap(itemMap, 'HOME_QUICK_ACCESS_ITEMS')) return false;
  const localMap = findVariable(renderer, 'itemsByAction');
  const orderedItems = findVariable(renderer, 'orderedItems');
  if (
    !identifier(localMap?.initializer, 'HOME_QUICK_ACCESS_ITEMS_BY_ACTION') ||
    !isSettingsOrderedCatalog(orderedItems?.initializer)
  ) {
    return false;
  }
  let usesFilteredLoop = false;
  visit(renderer, (node) => {
    if (
      !ts.isForOfStatement(node) ||
      !identifier(node.expression, 'orderedItems') ||
      !ts.isVariableDeclarationList(node.initializer) ||
      node.initializer.declarations.length !== 1 ||
      !identifier(node.initializer.declarations[0].name, 'item')
    ) {
      return;
    }
    visit(node.statement, (child) => {
      if (
        ts.isBinaryExpression(child) &&
        child.operatorToken.kind === ts.SyntaxKind.EqualsToken &&
        property(child.left, 'option', 'innerHTML') &&
        isHomeActionTemplate(child.right)
      ) {
        usesFilteredLoop = true;
      }
    });
  });
  return usesFilteredLoop;
}

function sidebarProof(sourceFile) {
  const controller = findFunction(sourceFile, 'createSidebarController');
  const actionMap = findVariable(sourceFile, 'itemsByAction');
  if (!controller || !isCatalogMap(actionMap, 'HOME_QUICK_ACCESS_ITEMS')) return false;
  const visibleItems = findVariable(controller, 'visibleItems');
  if (
    !callProperty(visibleItems?.initializer, 'getVisibleSidebarQuickAccessItems', 'deps') ||
    visibleItems.initializer.arguments.length !== 0
  ) {
    return false;
  }
  let guardedAssignment = false;
  visit(controller, (node) => {
    if (
      !callProperty(node, 'forEach', 'visibleItems') ||
      node.arguments.length !== 1 ||
      !arrowParameter(node.arguments[0], 'item') ||
      !ts.isBlock(node.arguments[0].body)
    ) {
      return;
    }
    const statements = node.arguments[0].body.statements;
    const lookup = statements.find((statement) => {
      if (!ts.isVariableStatement(statement)) return false;
      return statement.declarationList.declarations.some((declaration) => {
        if (!identifier(declaration.name, 'itemData')) return false;
        const initializer = declaration.initializer;
        return Boolean(
          callProperty(initializer, 'get', 'itemsByAction') &&
          initializer.arguments.length === 1 &&
          property(initializer.arguments[0], 'item', 'action')
        );
      });
    });
    if (!lookup) return;
    const guardIndex = statements.findIndex(
      (statement) =>
        ts.isIfStatement(statement) &&
        !statement.elseStatement &&
        ts.isPrefixUnaryExpression(statement.expression) &&
        statement.expression.operator === ts.SyntaxKind.ExclamationToken &&
        identifier(statement.expression.operand, 'itemData') &&
        ts.isReturnStatement(statement.thenStatement) &&
        !statement.thenStatement.expression
    );
    if (guardIndex < 0) return;
    let assignmentIndex = -1;
    for (let index = 0; index < statements.length; index += 1) {
      let found = false;
      visit(statements[index], (child) => {
        if (
          ts.isBinaryExpression(child) &&
          child.operatorToken.kind === ts.SyntaxKind.EqualsToken &&
          ts.isPropertyAccessExpression(child.left) &&
          child.left.name.text === 'action' &&
          property(child.right, 'item', 'action') &&
          ts.isPropertyAccessExpression(child.left.expression) &&
          child.left.expression.name.text === 'dataset' &&
          identifier(child.left.expression.expression, 'div')
        ) {
          found = true;
        }
      });
      if (found) {
        assignmentIndex = index;
        break;
      }
    }
    if (assignmentIndex > guardIndex) guardedAssignment = true;
  });
  return guardedAssignment;
}

function commandUnionProof(target) {
  const parameter = target?.parameters.find((entry) => identifier(entry.name, 'command'));
  const type = parameter?.type;
  if (!type) return null;
  const members = ts.isUnionTypeNode(type) ? type.types : [type];
  const values = members.map((member) =>
    ts.isLiteralTypeNode(member) && ts.isStringLiteralLike(member.literal)
      ? member.literal.text
      : null
  );
  const unique = new Set(values.filter((value) => value !== null));
  return values.length === FILE_OPERATION_COMMANDS.size &&
    values.every((value) => value !== null) &&
    unique.size === FILE_OPERATION_COMMANDS.size &&
    [...FILE_OPERATION_COMMANDS].every((value) => unique.has(value))
    ? values
    : null;
}

function commandInvocationProof(sourceFile) {
  const target = findFunction(sourceFile, 'runFileOperationWithConflictResolution');
  const commands = commandUnionProof(target);
  if (!target || !commands || !target.body) return false;
  let matched = false;
  visit(target.body, (node) => {
    if (
      !ts.isCallExpression(node) ||
      !identifier(node.expression, 'invoke') ||
      !identifier(node.arguments[0], 'command') ||
      !ts.isObjectLiteralExpression(node.arguments[1])
    ) {
      return;
    }
    const byName = new Map(
      node.arguments[1].properties.map((entry) => [
        nameOf(entry.name),
        ts.isPropertyAssignment(entry)
          ? entry.initializer
          : ts.isShorthandPropertyAssignment(entry)
            ? entry.name
            : null,
      ])
    );
    matched =
      identifier(byName.get('sourcePaths'), 'sourcePaths') &&
      identifier(byName.get('destPath'), 'destPath') &&
      identifier(byName.get('conflictBehavior'), 'behavior') &&
      byName.has('conflictResolutions') &&
      byName.has('operationId');
  });

  const dynamicCalls = [];
  const visitWithScope = (node, activeFunction) => {
    const isFunction =
      ts.isFunctionDeclaration(node) ||
      ts.isFunctionExpression(node) ||
      ts.isArrowFunction(node) ||
      ts.isMethodDeclaration(node);
    let scope = activeFunction;
    if (isFunction) {
      if (node.name && ts.isIdentifier(node.name)) scope = node.name.text;
      else if (
        (ts.isArrowFunction(node) || ts.isFunctionExpression(node)) &&
        ts.isVariableDeclaration(node.parent) &&
        ts.isIdentifier(node.parent.name)
      ) {
        scope = node.parent.name.text;
      }
    }
    if (
      ts.isCallExpression(node) &&
      identifier(node.expression, 'invoke') &&
      !ts.isStringLiteralLike(node.arguments[0])
    ) {
      dynamicCalls.push({
        command: identifier(node.arguments[0], 'command'),
        scope,
      });
    }
    node.forEachChild((child) => visitWithScope(child, scope));
  };
  visitWithScope(sourceFile, null);
  return (
    matched &&
    dynamicCalls.length === 1 &&
    dynamicCalls[0].command &&
    dynamicCalls[0].scope === 'runFileOperationWithConflictResolution'
  );
}

export function inspectDynamicInputSources(homeSource, sidebarSource, tauriApiSource) {
  const homeFile = parse(homeSource, 'src/home.ts');
  const sidebarFile = parse(sidebarSource, 'src/rendererSidebar.ts');
  const tauriFile = parse(tauriApiSource, 'src/tauri-api.ts');
  const values = homeFile ? catalogValues(homeFile) : null;
  return {
    homeFiniteCatalog: values !== null,
    homeCatalogValues: values ?? [],
    homeUsesFilteredCatalog: Boolean(homeFile && homeRendererProof(homeFile)),
    sidebarUsesGuardedCatalog: Boolean(sidebarFile && sidebarProof(sidebarFile)),
    tauriUsesTypedFunctionInvocation: Boolean(tauriFile && commandInvocationProof(tauriFile)),
  };
}
