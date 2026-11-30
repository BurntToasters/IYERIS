import fs from 'node:fs';
import { decodeRgbaPng, rgbaPixelAt } from './preview-fixture-images.mjs';

function pixelScale(image, json) {
  const [width, height] = json.viewport ?? [];
  return width > 0 && height > 0 ? [image.width / width, image.height / height] : null;
}

function iconMask(image, scale, rect, minimumChannelDelta) {
  const [left, top, width, height] = rect;
  const x0 = Math.max(0, Math.floor(left * scale[0]));
  const y0 = Math.max(0, Math.floor(top * scale[1]));
  const x1 = Math.min(image.width, Math.ceil((left + width) * scale[0]));
  const y1 = Math.min(image.height, Math.ceil((top + height) * scale[1]));
  const samples = [
    rgbaPixelAt(image, Math.min(x1 - 1, x0 + 1), Math.min(y1 - 1, y0 + 1)),
    rgbaPixelAt(image, Math.max(x0, x1 - 2), Math.min(y1 - 1, y0 + 1)),
    rgbaPixelAt(image, Math.min(x1 - 1, x0 + 1), Math.max(y0, y1 - 2)),
    rgbaPixelAt(image, Math.max(x0, x1 - 2), Math.max(y0, y1 - 2)),
  ];
  const background = [0, 1, 2].map((channel) =>
    Math.round(samples.reduce((sum, pixel) => sum + pixel[channel], 0) / samples.length)
  );
  const mask = [];
  let inkPixels = 0;
  for (let y = y0; y < y1; y += 1) {
    for (let x = x0; x < x1; x += 1) {
      const pixel = rgbaPixelAt(image, x, y);
      const ink =
        pixel[3] > 80 &&
        Math.max(
          Math.abs(pixel[0] - background[0]),
          Math.abs(pixel[1] - background[1]),
          Math.abs(pixel[2] - background[2])
        ) >= minimumChannelDelta;
      mask.push(ink);
      if (ink) inkPixels += 1;
    }
  }
  return { mask, inkPixels, size: [x1 - x0, y1 - y0], background };
}

function loadIcon(json, image, key, minimumChannelDelta) {
  const element = (json.elements ?? []).find((candidate) => candidate.key === key);
  if (!Array.isArray(element?.rect) || element.rect.length !== 4) {
    return { failure: `${key} has no rendered bounds` };
  }
  const scale = pixelScale(image, json);
  if (!scale) return { failure: 'screenshot tree has no viewport dimensions' };
  const rendered = iconMask(image, scale, element.rect, minimumChannelDelta);
  return { key, bounds: element.rect, ...rendered };
}

function focusRingEvidence(json, image, contract) {
  const element = (json.elements ?? []).find((candidate) => candidate.key === contract.key);
  if (!Array.isArray(element?.rect) || element.rect.length !== 4) {
    return { failure: `${contract.key} has no rendered bounds for its focus ring` };
  }
  const scale = pixelScale(image, json);
  if (!scale) return { failure: 'screenshot tree has no viewport dimensions' };
  const [left, top, width, height] = element.rect;
  const x0 = Math.max(0, Math.floor(left * scale[0]));
  const y0 = Math.max(0, Math.floor(top * scale[1]));
  const x1 = Math.min(image.width, Math.ceil((left + width) * scale[0]));
  const y1 = Math.min(image.height, Math.ceil((top + height) * scale[1]));
  const scaleUnit = Math.min(scale[0], scale[1]);
  const borderThickness = Math.max(1, Math.ceil((contract.borderThickness ?? 2) * scaleUnit));
  const innerInset = Math.max(
    borderThickness + 1,
    Math.ceil((contract.innerReferenceInset ?? 6) * scaleUnit)
  );
  const cornerPadding = Math.ceil((contract.cornerPadding ?? 8) * scaleUnit);
  const minimumChannelDelta = contract.minimumChannelDelta ?? 48;
  let samplePixels = 0;
  let contrastPixels = 0;
  const compare = (edgeX, edgeY, innerX, innerY) => {
    const edge = rgbaPixelAt(image, edgeX, edgeY);
    const inner = rgbaPixelAt(image, innerX, innerY);
    if (edge[3] <= 80 || inner[3] <= 80) return;
    samplePixels += 1;
    const delta = Math.max(
      Math.abs(edge[0] - inner[0]),
      Math.abs(edge[1] - inner[1]),
      Math.abs(edge[2] - inner[2])
    );
    if (delta >= minimumChannelDelta) contrastPixels += 1;
  };

  const verticalStart = Math.min(y1, y0 + cornerPadding);
  const verticalEnd = Math.max(verticalStart, y1 - cornerPadding);
  for (let y = verticalStart; y < verticalEnd; y += 1) {
    for (let offset = 0; offset < borderThickness; offset += 1) {
      compare(x0 + offset, y, Math.min(x1 - 1, x0 + innerInset), y);
      compare(Math.max(x0, x1 - 1 - offset), y, Math.max(x0, x1 - 1 - innerInset), y);
    }
  }

  const horizontalStart = Math.min(x1, x0 + cornerPadding);
  const horizontalEnd = Math.max(horizontalStart, x1 - cornerPadding);
  for (let x = horizontalStart; x < horizontalEnd; x += 1) {
    for (let offset = 0; offset < borderThickness; offset += 1) {
      compare(x, y0 + offset, x, Math.min(y1 - 1, y0 + innerInset));
      compare(x, Math.max(y0, y1 - 1 - offset), x, Math.max(y0, y1 - 1 - innerInset));
    }
  }

  const contrastFraction = samplePixels > 0 ? contrastPixels / samplePixels : 0;
  return {
    key: contract.key,
    bounds: element.rect,
    contrastPixels,
    samplePixels,
    contrastFraction,
  };
}

export function checkFolderIconPixels(json, pngPath, contract, outDir) {
  const failures = [];
  const observed = [];
  let image;
  try {
    image = decodeRgbaPng(fs.readFileSync(pngPath));
  } catch (error) {
    return {
      ok: false,
      observed,
      failures: [`could not decode folder icon screenshot: ${error.message}`],
    };
  }

  const minimumChannelDelta = contract.minimumChannelDelta ?? 18;
  for (const item of contract.icons ?? []) {
    const current = loadIcon(json, image, item.key, minimumChannelDelta);
    if (current.failure) {
      failures.push(current.failure);
      continue;
    }
    observed.push(current);
    if (current.inkPixels < (item.minimumInkPixels ?? 5)) {
      failures.push(
        `${item.key} has ${current.inkPixels} visible ink pixels, expected at least ${item.minimumInkPixels ?? 5}`
      );
    }
  }

  let focusRing;
  if (contract.focusRing) {
    focusRing = focusRingEvidence(json, image, contract.focusRing);
    if (focusRing.failure) {
      failures.push(focusRing.failure);
    } else {
      const minimumContrastFraction = contract.focusRing.minimumContrastFraction ?? 0.2;
      if (focusRing.contrastFraction < minimumContrastFraction) {
        failures.push(
          `${contract.focusRing.key} focus ring contrast is ${(focusRing.contrastFraction * 100).toFixed(1)}%, expected at least ${(minimumContrastFraction * 100).toFixed(1)}%`
        );
      }
    }
  }

  let comparisons = [];
  if (contract.compareScenario) {
    const stem = `browser-${contract.compareScenario}`;
    try {
      const referenceJson = JSON.parse(fs.readFileSync(`${outDir}/${stem}.json`, 'utf8'));
      const referenceImage = decodeRgbaPng(fs.readFileSync(`${outDir}/${stem}.png`));
      comparisons = (contract.comparePairs ?? []).map((pair) => {
        const current = loadIcon(json, image, pair.key, minimumChannelDelta);
        const reference = loadIcon(referenceJson, referenceImage, pair.referenceKey ?? pair.key, minimumChannelDelta);
        if (current.failure || reference.failure) {
          const failure = current.failure ?? reference.failure;
          failures.push(`${pair.key} comparison: ${failure}`);
          return { key: pair.key, failure };
        }
        if (JSON.stringify(current.size) !== JSON.stringify(reference.size)) {
          failures.push(`${pair.key} comparison has different rendered pixel dimensions`);
          return { key: pair.key, failure: 'rendered dimensions differ' };
        }
        const changedPixels = current.mask.reduce(
          (count, ink, index) => count + Number(ink !== reference.mask[index]),
          0
        );
        if (
          pair.minimumChangedPixels !== undefined &&
          changedPixels < pair.minimumChangedPixels
        ) {
          failures.push(
            `${pair.key} differs from baseline in ${changedPixels} glyph pixels, expected at least ${pair.minimumChangedPixels}`
          );
        }
        if (
          pair.maximumChangedPixels !== undefined &&
          changedPixels > pair.maximumChangedPixels
        ) {
          failures.push(
            `${pair.key} differs from baseline in ${changedPixels} glyph pixels, expected at most ${pair.maximumChangedPixels}`
          );
        }
        return { key: pair.key, referenceKey: pair.referenceKey ?? pair.key, changedPixels };
      });
    } catch (error) {
      failures.push(`could not compare folder icon pixels with ${contract.compareScenario}: ${error.message}`);
    }
  }

  for (const pair of contract.compareWithin ?? []) {
    const current = loadIcon(json, image, pair.key, minimumChannelDelta);
    const reference = loadIcon(json, image, pair.referenceKey, minimumChannelDelta);
    if (current.failure || reference.failure) {
      const failure = current.failure ?? reference.failure;
      failures.push(`${pair.key} within-screenshot comparison: ${failure}`);
      comparisons.push({ key: pair.key, referenceKey: pair.referenceKey, failure });
      continue;
    }
    if (JSON.stringify(current.size) !== JSON.stringify(reference.size)) {
      failures.push(`${pair.key} within-screenshot comparison has different rendered pixel dimensions`);
      comparisons.push({
        key: pair.key,
        referenceKey: pair.referenceKey,
        failure: 'rendered dimensions differ',
      });
      continue;
    }
    const changedPixels = current.mask.reduce(
      (count, ink, index) => count + Number(ink !== reference.mask[index]),
      0
    );
    if (
      pair.minimumChangedPixels !== undefined &&
      changedPixels < pair.minimumChangedPixels
    ) {
      failures.push(
        `${pair.key} differs from ${pair.referenceKey} in ${changedPixels} glyph pixels, expected at least ${pair.minimumChangedPixels}`
      );
    }
    if (
      pair.maximumChangedPixels !== undefined &&
      changedPixels > pair.maximumChangedPixels
    ) {
      failures.push(
        `${pair.key} differs from ${pair.referenceKey} in ${changedPixels} glyph pixels, expected at most ${pair.maximumChangedPixels}`
      );
    }
    comparisons.push({ key: pair.key, referenceKey: pair.referenceKey, changedPixels });
  }

  return {
    ok: failures.length === 0,
    screenshot: { width: image.width, height: image.height },
    observed,
    comparisons,
    ...(focusRing ? { focusRing } : {}),
    failures,
  };
}
