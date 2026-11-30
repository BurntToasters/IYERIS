import fs from 'node:fs';
import {
  decodeRgbaPng,
  rgbaPixelAt,
} from '../crates/iyeris-app/scripts/preview-fixture-images.mjs';

function findNode(root, key) {
  const pending = root ? [root] : [];
  while (pending.length) {
    const node = pending.pop();
    if (node?.key === key) return node;
    for (const child of node?.children ?? []) pending.push(child);
  }
  return null;
}

function validBounds(node) {
  return (
    Array.isArray(node?.bounds) &&
    node.bounds.length === 4 &&
    node.bounds.every(Number.isFinite) &&
    node.bounds[2] > 0 &&
    node.bounds[3] > 0
  );
}

function chroma(pixel) {
  return Math.max(pixel[0], pixel[1], pixel[2]) - Math.min(pixel[0], pixel[1], pixel[2]);
}

function maxRgbDelta(left, right) {
  return Math.max(
    Math.abs(left[0] - right[0]),
    Math.abs(left[1] - right[1]),
    Math.abs(left[2] - right[2])
  );
}

export function checkSyntaxColorEvidence({
  enabledTree,
  enabledPngPath,
  plainTreePath,
  plainPngPath,
  contract,
}) {
  const failures = [];
  const evidence = {
    enabledKey: contract.enabledKey,
    plainKey: contract.plainKey,
    baseline: contract.scenario,
    regionPoints: null,
    regionPixels: null,
    pixelThresholds: {
      minimumColorOnlyPixels: contract.minimumColorOnlyPixels ?? 25,
      enabledChromaAtLeast: 24,
      plainChromaAtMost: 14,
      colorDeltaAtLeast: 18,
    },
    colorOnlyGlyphPixels: 0,
    enabledChromaticPixels: 0,
    comparedPixels: 0,
  };
  let plainTree;
  try {
    plainTree = JSON.parse(fs.readFileSync(plainTreePath, 'utf8'));
  } catch (error) {
    return {
      evidence,
      failures: [`could not read monochrome syntax tree: ${error.message}`],
    };
  }
  const enabledNode = findNode(enabledTree.accessibility, contract.enabledKey);
  const plainNode = findNode(plainTree.accessibility, contract.plainKey);

  if (!validBounds(enabledNode)) failures.push(`${contract.enabledKey} has no valid text bounds`);
  if (!validBounds(plainNode)) failures.push(`${contract.plainKey} has no valid text bounds`);
  if (failures.length) return { evidence, failures };

  const enabledViewport = enabledTree.viewport;
  const plainViewport = plainTree.viewport;
  if (
    !Array.isArray(enabledViewport) ||
    enabledViewport.length !== 2 ||
    enabledViewport.some((value) => !Number.isFinite(value) || value <= 0) ||
    !Array.isArray(plainViewport) ||
    plainViewport.length !== 2 ||
    plainViewport.some((value) => !Number.isFinite(value) || value <= 0) ||
    enabledViewport.some((value, index) => value !== plainViewport[index])
  ) {
    failures.push('enabled and monochrome syntax captures have different or invalid viewports');
    return { evidence, failures };
  }

  const [enabledX, enabledY, enabledWidth, enabledHeight] = enabledNode.bounds;
  const [plainX, plainY, plainWidth, plainHeight] = plainNode.bounds;
  const left = Math.max(0, enabledX, plainX);
  const top = Math.max(0, enabledY, plainY);
  const right = Math.min(enabledViewport[0], enabledX + enabledWidth, plainX + plainWidth);
  const bottom = Math.min(enabledViewport[1], enabledY + enabledHeight, plainY + plainHeight);
  if (right <= left || bottom <= top) {
    failures.push('enabled and monochrome syntax text bounds do not overlap in the viewport');
    return { evidence, failures };
  }
  evidence.regionPoints = [left, top, right - left, bottom - top];

  try {
    const enabledImage = decodeRgbaPng(fs.readFileSync(enabledPngPath));
    const plainImage = decodeRgbaPng(fs.readFileSync(plainPngPath));
    if (enabledImage.width !== plainImage.width || enabledImage.height !== plainImage.height) {
      failures.push('enabled and monochrome syntax screenshots have different pixel sizes');
      return { evidence, failures };
    }
    const scaleX = enabledImage.width / enabledViewport[0];
    const scaleY = enabledImage.height / enabledViewport[1];
    const pixelLeft = Math.max(0, Math.floor(left * scaleX));
    const pixelTop = Math.max(0, Math.floor(top * scaleY));
    const pixelRight = Math.min(enabledImage.width, Math.ceil(right * scaleX));
    const pixelBottom = Math.min(enabledImage.height, Math.ceil(bottom * scaleY));
    const pixelCount = (pixelRight - pixelLeft) * (pixelBottom - pixelTop);
    evidence.regionPixels = [pixelLeft, pixelTop, pixelRight - pixelLeft, pixelBottom - pixelTop];
    if (pixelCount <= 0 || pixelCount > 2_000_000) {
      failures.push(`syntax source screenshot region has invalid size (${pixelCount} pixels)`);
      return { evidence, failures };
    }

    const enabledChromaMin = evidence.pixelThresholds.enabledChromaAtLeast;
    const plainChromaMax = evidence.pixelThresholds.plainChromaAtMost;
    const colorDeltaMin = evidence.pixelThresholds.colorDeltaAtLeast;
    for (let y = pixelTop; y < pixelBottom; y += 1) {
      for (let x = pixelLeft; x < pixelRight; x += 1) {
        const enabledPixel = rgbaPixelAt(enabledImage, x, y);
        const plainPixel = rgbaPixelAt(plainImage, x, y);
        const enabledChroma = chroma(enabledPixel);
        if (enabledChroma >= enabledChromaMin) evidence.enabledChromaticPixels += 1;
        if (
          enabledPixel[3] >= 200 &&
          plainPixel[3] >= 200 &&
          enabledChroma >= enabledChromaMin &&
          chroma(plainPixel) <= plainChromaMax &&
          maxRgbDelta(enabledPixel, plainPixel) >= colorDeltaMin
        ) {
          evidence.colorOnlyGlyphPixels += 1;
        }
      }
    }
    evidence.comparedPixels = pixelCount;
    const minimum = evidence.pixelThresholds.minimumColorOnlyPixels;
    if (evidence.colorOnlyGlyphPixels < minimum) {
      failures.push(
        `enabled syntax screenshot has ${evidence.colorOnlyGlyphPixels} colored glyph pixels over monochrome source, expected at least ${minimum}`
      );
    }
  } catch (error) {
    failures.push(`could not compare syntax screenshot pixels: ${error.message}`);
  }
  return { evidence, failures };
}
