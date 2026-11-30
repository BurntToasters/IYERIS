import fs from 'node:fs';
import { decodeRgbaPng, rgbaPixelAt } from './preview-fixture-images.mjs';

export function checkToolbarIconPixels(json, pngPath, contract) {
  const failures = [];
  const elements = new Map((json.elements ?? []).map((element) => [element.key, element]));
  const [viewportWidth, viewportHeight] = json.viewport ?? [];
  const observed = [];
  if (!(viewportWidth > 0 && viewportHeight > 0)) {
    return { ok: false, observed, failures: ['screenshot tree has no viewport dimensions'] };
  }

  try {
    const screenshot = decodeRgbaPng(fs.readFileSync(pngPath));
    const scaleX = screenshot.width / viewportWidth;
    const scaleY = screenshot.height / viewportHeight;
    for (const key of contract.buttons) {
      const icon = elements.get(`${key}-icon`);
      const button = elements.get(key);
      if (!icon || !Array.isArray(icon.rect) || icon.rect.length !== 4) {
        failures.push(`${key} has no keyed vector icon bounds`);
        continue;
      }
      if (!button || !Array.isArray(button.rect) || button.rect.length !== 4) {
        failures.push(`${key} has no button bounds to compare with its icon`);
        continue;
      }
      const [left, top, width, height] = icon.rect;
      const [buttonLeft, buttonTop, buttonWidth, buttonHeight] = button.rect;
      if (
        width < contract.minimumIconPoints ||
        height < contract.minimumIconPoints ||
        left < buttonLeft ||
        top < buttonTop ||
        left + width > buttonLeft + buttonWidth ||
        top + height > buttonTop + buttonHeight
      ) {
        failures.push(
          `${key} icon bounds ${JSON.stringify(icon.rect)} are too small or outside its button ${JSON.stringify(button.rect)}`
        );
        continue;
      }

      const middleY = Math.floor((top + height / 2) * scaleY);
      const beforeX = Math.floor((left - 2) * scaleX);
      const afterX = Math.ceil((left + width + 2) * scaleX);
      const backgroundSamples = [
        rgbaPixelAt(screenshot, beforeX, middleY),
        rgbaPixelAt(screenshot, afterX, middleY),
      ];
      const background = [0, 1, 2].map((channel) =>
        Math.round(backgroundSamples.reduce((sum, pixel) => sum + pixel[channel], 0) / 2)
      );
      const pixelLeft = Math.max(0, Math.floor(left * scaleX));
      const pixelTop = Math.max(0, Math.floor(top * scaleY));
      const pixelRight = Math.min(screenshot.width, Math.ceil((left + width) * scaleX));
      const pixelBottom = Math.min(screenshot.height, Math.ceil((top + height) * scaleY));
      let inkPixels = 0;
      for (let y = pixelTop; y < pixelBottom; y += 1) {
        for (let x = pixelLeft; x < pixelRight; x += 1) {
          const pixel = rgbaPixelAt(screenshot, x, y);
          const delta = Math.max(
            Math.abs(pixel[0] - background[0]),
            Math.abs(pixel[1] - background[1]),
            Math.abs(pixel[2] - background[2])
          );
          if (pixel[3] > 80 && delta >= contract.minimumChannelDelta) inkPixels += 1;
        }
      }
      observed.push({ key, bounds: icon.rect, inkPixels, background });
      if (inkPixels < contract.minimumInkPixels) {
        failures.push(
          `${key} icon produced ${inkPixels} contrasting pixels, expected at least ${contract.minimumInkPixels}`
        );
      }
    }
    return {
      ok: failures.length === 0,
      screenshot: { width: screenshot.width, height: screenshot.height },
      scale: [scaleX, scaleY],
      observed,
      failures,
    };
  } catch (error) {
    failures.push(`could not inspect toolbar icon screenshot pixels: ${error.message}`);
    return { ok: false, observed, failures };
  }
}
