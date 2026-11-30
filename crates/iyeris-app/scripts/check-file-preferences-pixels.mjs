import fs from 'node:fs';
import { decodeRgbaPng, rgbaPixelAt } from './preview-fixture-images.mjs';

function nodeFor(json, key) {
  const visit = (node) => {
    if (node?.key === key) return node;
    for (const child of node?.children ?? []) {
      const found = visit(child);
      if (found) return found;
    }
    return null;
  };
  return visit(json.accessibility) ?? (json.elements ?? []).find((element) => element.key === key);
}

function region(json, image, key, fallbackBounds) {
  const node = nodeFor(json, key);
  const bounds = node?.bounds ?? node?.rect ?? fallbackBounds;
  const [viewWidth, viewHeight] = json.viewport ?? [];
  if (!Array.isArray(bounds) || bounds.length !== 4 || viewWidth <= 0 || viewHeight <= 0) {
    return { failure: `${key} has no rendered bounds` };
  }
  const scaleX = image.width / viewWidth;
  const scaleY = image.height / viewHeight;
  const x0 = Math.max(0, Math.floor(bounds[0] * scaleX));
  const y0 = Math.max(0, Math.floor(bounds[1] * scaleY));
  const x1 = Math.min(image.width, Math.ceil((bounds[0] + bounds[2]) * scaleX));
  const y1 = Math.min(image.height, Math.ceil((bounds[1] + bounds[3]) * scaleY));
  if (x1 <= x0 || y1 <= y0) return { failure: `${key} has empty pixel bounds` };
  const corners = [
    rgbaPixelAt(image, x0, y0),
    rgbaPixelAt(image, x1 - 1, y0),
    rgbaPixelAt(image, x0, y1 - 1),
    rgbaPixelAt(image, x1 - 1, y1 - 1),
  ];
  const background = [0, 1, 2].map((channel) =>
    Math.round(corners.reduce((sum, pixel) => sum + pixel[channel], 0) / corners.length)
  );
  const pixels = [];
  let inkPixels = 0;
  for (let y = y0; y < y1; y += 1) {
    for (let x = x0; x < x1; x += 1) {
      const pixel = rgbaPixelAt(image, x, y);
      pixels.push(pixel);
      if (
        pixel[3] > 80 &&
        Math.max(...background.map((channel, index) => Math.abs(pixel[index] - channel))) >= 16
      ) {
        inkPixels += 1;
      }
    }
  }
  return { key, bounds, pixelBounds: [x0, y0, x1 - x0, y1 - y0], pixels, inkPixels };
}

export function checkFilePreferencesPixels(json, pngPath, contract, outDir) {
  const failures = [];
  let image;
  try {
    image = decodeRgbaPng(fs.readFileSync(pngPath));
  } catch (error) {
    return { ok: false, observed: [], comparisons: [], failures: [`could not decode preference screenshot: ${error.message}`] };
  }
  const observed = [];
  for (const item of contract.regions ?? []) {
    const result = region(json, image, item.key);
    if (result.failure) {
      failures.push(result.failure);
      continue;
    }
    observed.push({ key: result.key, bounds: result.bounds, pixelBounds: result.pixelBounds, inkPixels: result.inkPixels });
    if (result.inkPixels < (item.minimumInkPixels ?? 1)) {
      failures.push(`${item.key} has ${result.inkPixels} visible pixels, expected at least ${item.minimumInkPixels ?? 1}`);
    }
  }
  const comparisons = [];
  if (contract.compareScenario) {
    const stem = `browser-${contract.compareScenario}`;
    try {
      const beforeJson = JSON.parse(fs.readFileSync(`${outDir}/${stem}.json`, 'utf8'));
      const beforeImage = decodeRgbaPng(fs.readFileSync(`${outDir}/${stem}.png`));
      if (beforeImage.width !== image.width || beforeImage.height !== image.height) {
        failures.push('preference screenshots have different pixel dimensions');
      }
      for (const item of contract.comparisons ?? []) {
        const before = region(beforeJson, beforeImage, item.key);
        const after = region(json, image, item.key, before.bounds);
        if (before.failure || after.failure) {
          const failure = before.failure ?? after.failure;
          failures.push(`${item.key} comparison: ${failure}`);
          comparisons.push({ key: item.key, failure });
          continue;
        }
        if (before.pixels.length !== after.pixels.length) {
          failures.push(`${item.key} comparison has different region dimensions`);
          comparisons.push({ key: item.key, failure: 'region dimensions differ' });
          continue;
        }
        let changedPixels = 0;
        for (let index = 0; index < before.pixels.length; index += 1) {
          if (before.pixels[index].some((value, channel) => Math.abs(value - after.pixels[index][channel]) > 20)) {
            changedPixels += 1;
          }
        }
        comparisons.push({ key: item.key, changedPixels, pixelBounds: before.pixelBounds });
        if (changedPixels < (item.minimumChangedPixels ?? 1)) {
          failures.push(`${item.key} changed ${changedPixels} pixels, expected at least ${item.minimumChangedPixels ?? 1}`);
        }
      }
    } catch (error) {
      failures.push(`could not compare preference screenshots with ${contract.compareScenario}: ${error.message}`);
    }
  }
  return {
    ok: failures.length === 0,
    screenshot: { width: image.width, height: image.height },
    observed,
    comparisons,
    failures,
  };
}
