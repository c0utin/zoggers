import path from 'node:path';
import { decodePNG, encodePNG } from './png.js';
import { removeBackgroundChroma } from './hd-animation.js';
import { compileDirectedPrompt } from './world-planner.js';

/**
 * Agent-Native Generation Handoff + Connected-Component Auto-Slicer.
 * Designed to run directly inside Antigravity or Gemini (zero API keys, zero paid MCP):
 * compiles a reference-chained task spec for the host agent's native image generator,
 * and auto-slices generated production sheets into individual transparent RGBA PNGs.
 */

/**
 * Build a self-contained generation task for Antigravity / Gemini's built-in image generator.
 * Chains local World Bible reference images so every asset shares one unmistakable art style.
 */
export function buildAgentGenerationTask(bible, brief, {
  worldSlug = 'verdigris-sun-gold',
  aspectRatio,
} = {}) {
  const prompt = compileDirectedPrompt(bible, brief);
  const resolvedAspect = aspectRatio || (brief.category === 'environment' ? '16:9' : '1:1');
  const safeId = String(brief.id || 'asset').toLowerCase().replace(/[^a-z0-9-_]+/g, '_');
  const outputPath = path.join('worlds', worldSlug, 'generated', `${safeId}.png`);

  return {
    mode: 'agent-native',
    worldName: bible.worldName,
    paradigmId: bible.paradigmId,
    assetId: brief.id,
    category: brief.category,
    aspectRatio: resolvedAspect,
    referencePaths: bible.referenceChain || [],
    outputPath,
    prompt,
  };
}

/**
 * Connected-component bounding-box auto-slicer:
 * Strips solid studio background -> finds every distinct painted asset/frame ->
 * crops each into its own transparent RGBA PNG with clean padding.
 */
export function autoSliceAssetSheet(pngBuffer, {
  tolerance = 42,
  feather = 14,
  minArea = 100,
  padding = 4,
} = {}) {
  const { width, height, rgba } = decodePNG(pngBuffer);
  const alphaRgba = removeBackgroundChroma(width, height, rgba, { tolerance, feather });

  const visited = new Uint8Array(width * height);
  const boxes = [];

  for (let y = 0; y < height; y++) {
    for (let x = 0; x < width; x++) {
      const p = y * width + x;
      if (visited[p] || alphaRgba[p * 4 + 3] <= 20) continue;

      let minX = x, maxX = x, minY = y, maxY = y, area = 0;
      const queue = [p];
      visited[p] = 1;
      let head = 0;
      while (head < queue.length) {
        const cur = queue[head++];
        const cx = cur % width;
        const cy = (cur - cx) / width;
        area++;
        if (cx < minX) minX = cx;
        if (cx > maxX) maxX = cx;
        if (cy < minY) minY = cy;
        if (cy > maxY) maxY = cy;

        const neighbors = [
          cx > 0 ? cur - 1 : -1,
          cx < width - 1 ? cur + 1 : -1,
          cy > 0 ? cur - width : -1,
          cy < height - 1 ? cur + width : -1,
        ];
        for (const n of neighbors) {
          if (n >= 0 && !visited[n] && alphaRgba[n * 4 + 3] > 20) {
            visited[n] = 1;
            queue.push(n);
          }
        }
      }

      if (area >= minArea) {
        boxes.push({ minX, minY, maxX, maxY, area });
      }
    }
  }

  // Sort left-to-right, top-to-bottom (row-aware)
  boxes.sort((a, b) => (Math.abs(a.minY - b.minY) > 40 ? a.minY - b.minY : a.minX - b.minX));

  return boxes.map((b, index) => {
    const cw = (b.maxX - b.minX + 1) + padding * 2;
    const ch = (b.maxY - b.minY + 1) + padding * 2;
    const crop = new Uint8Array(cw * ch * 4);
    for (let y = b.minY; y <= b.maxY; y++) {
      for (let x = b.minX; x <= b.maxX; x++) {
        const si = (y * width + x) * 4;
        const di = ((y - b.minY + padding) * cw + (x - b.minX + padding)) * 4;
        crop[di] = alphaRgba[si];
        crop[di + 1] = alphaRgba[si + 1];
        crop[di + 2] = alphaRgba[si + 2];
        crop[di + 3] = alphaRgba[si + 3];
      }
    }
    return {
      index,
      x: b.minX,
      y: b.minY,
      width: cw,
      height: ch,
      area: b.area,
      png: encodePNG(cw, ch, crop),
    };
  });
}
