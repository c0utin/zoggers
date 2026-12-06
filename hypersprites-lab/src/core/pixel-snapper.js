import { encodePNG } from './png.js';
import { hexToRgba, colorDistSq, snapColorToPalette } from './pixel-grid.js';

// Deterministic Mulberry32 PRNG so K-Means++ quantization is 100% reproducible
function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/**
 * Stage 1: Seeded K-Means++ palette quantization on opaque pixels.
 */
function quantizePalette(rgba, kColors, { seed = 42, maxIterations = 15 } = {}) {
  const samples = [];
  const step = Math.max(1, Math.floor((rgba.length / 4) / 4096));
  for (let i = 0; i < rgba.length; i += 4 * step) {
    if (rgba[i + 3] >= 128) {
      samples.push([rgba[i], rgba[i + 1], rgba[i + 2]]);
    }
  }
  if (samples.length === 0) return [[0, 0, 0, 255]];

  const k = Math.min(kColors, samples.length);
  const rand = mulberry32(seed);
  const centroids = [samples[Math.floor(rand() * samples.length)].slice()];

  // K-Means++ initialization
  while (centroids.length < k) {
    let total = 0;
    const dists = samples.map((s) => {
      let minD = Infinity;
      for (const c of centroids) {
        const d = colorDistSq(s, c);
        if (d < minD) minD = d;
      }
      total += minD;
      return minD;
    });
    if (total === 0) break;
    let target = rand() * total;
    let picked = samples[samples.length - 1];
    for (let i = 0; i < samples.length; i++) {
      target -= dists[i];
      if (target <= 0) {
        picked = samples[i];
        break;
      }
    }
    centroids.push(picked.slice());
  }

  for (let iter = 0; iter < maxIterations; iter++) {
    const sums = centroids.map(() => [0, 0, 0, 0]);
    for (const s of samples) {
      let bestIdx = 0;
      let bestD = Infinity;
      for (let ci = 0; ci < centroids.length; ci++) {
        const d = colorDistSq(s, centroids[ci]);
        if (d < bestD) {
          bestD = d;
          bestIdx = ci;
        }
      }
      sums[bestIdx][0] += s[0];
      sums[bestIdx][1] += s[1];
      sums[bestIdx][2] += s[2];
      sums[bestIdx][3] += 1;
    }
    let moved = 0;
    for (let ci = 0; ci < centroids.length; ci++) {
      if (sums[ci][3] > 0) {
        const nr = Math.round(sums[ci][0] / sums[ci][3]);
        const ng = Math.round(sums[ci][1] / sums[ci][3]);
        const nb = Math.round(sums[ci][2] / sums[ci][3]);
        moved += Math.abs(nr - centroids[ci][0]) + Math.abs(ng - centroids[ci][1]) + Math.abs(nb - centroids[ci][2]);
        centroids[ci] = [nr, ng, nb];
      }
    }
    if (moved === 0) break;
  }

  return centroids.map(([r, g, b]) => [r, g, b, 255]);
}

/**
 * Stage 2: Build 1D gradient profiles and estimate virtual pixel step size via median peak spacing.
 */
function detectAxisStep(profile, minDistance = 2, peakMultiplier = 0.2) {
  let maxVal = 0;
  for (let i = 0; i < profile.length; i++) {
    if (profile[i] > maxVal) maxVal = profile[i];
  }
  if (maxVal === 0) return null;

  const threshold = maxVal * peakMultiplier;
  const peaks = [];
  for (let i = 1; i < profile.length - 1; i++) {
    if (profile[i] >= threshold && profile[i] >= profile[i - 1] && profile[i] >= profile[i + 1]) {
      if (peaks.length === 0 || i - peaks[peaks.length - 1] >= minDistance) {
        peaks.push(i);
      } else if (profile[i] > profile[peaks[peaks.length - 1]]) {
        peaks[peaks.length - 1] = i;
      }
    }
  }
  if (peaks.length < 3) return null;

  const diffs = [];
  for (let i = 1; i < peaks.length; i++) diffs.push(peaks[i] - peaks[i - 1]);
  diffs.sort((a, b) => a - b);
  return diffs[Math.floor(diffs.length / 2)];
}

/**
 * Stage 3: Edge-following walker that snaps grid cuts to local gradient peaks.
 */
function walkCuts(profile, length, step, searchRatio = 0.35) {
  const cuts = [0];
  let mean = 0;
  for (let i = 0; i < profile.length; i++) mean += profile[i];
  mean /= Math.max(1, profile.length);

  const window = Math.max(1, Math.round(step * searchRatio));
  let pos = step;
  while (pos < length - step * 0.4) {
    const start = Math.max(cuts[cuts.length - 1] + 1, Math.round(pos - window));
    const end = Math.min(length - 1, Math.round(pos + window));
    let bestIdx = Math.round(pos);
    let bestVal = -1;
    for (let i = start; i <= end; i++) {
      if (profile[i] > bestVal) {
        bestVal = profile[i];
        bestIdx = i;
      }
    }
    const chosen = bestVal >= mean * 0.5 ? bestIdx : Math.round(pos);
    cuts.push(chosen);
    pos = chosen + step;
  }
  cuts.push(length);
  return cuts;
}

/**
 * Full 4-stage Sprite Fusion Pixel Snapper algorithm:
 * 1) Palette quantization (K-Means++ or custom hex palette)
 * 2) Column/Row gradient profile + peak spacing estimation
 * 3) Edge-following walker with uniform-grid fallback
 * 4) Majority-vote color resampling per snapped cell
 */
export function snapPixels(width, height, rgba, {
  kColors = 16,
  seed = 42,
  pixelSize = 0,
  paletteHex = null,
  maxStepRatio = 1.8,
} = {}) {
  // Stage 1: Palette
  const palette = paletteHex?.length
    ? paletteHex.map(hexToRgba).filter((c) => c[3] >= 128)
    : quantizePalette(rgba, kColors, { seed });

  const quantized = new Uint8Array(rgba.length);
  for (let i = 0; i < rgba.length; i += 4) {
    const snapped = snapColorToPalette([rgba[i], rgba[i + 1], rgba[i + 2], rgba[i + 3]], palette);
    quantized[i] = snapped[0];
    quantized[i + 1] = snapped[1];
    quantized[i + 2] = snapped[2];
    quantized[i + 3] = snapped[3];
  }

  // Stage 2: Grayscale + gradient profiles
  const gray = new Float32Array(width * height);
  for (let i = 0, p = 0; i < rgba.length; i += 4, p++) {
    gray[p] = rgba[i + 3] < 128 ? -128 : (0.299 * rgba[i] + 0.587 * rgba[i + 1] + 0.114 * rgba[i + 2]);
  }

  const colProf = new Float32Array(width);
  const rowProf = new Float32Array(height);
  for (let y = 0; y < height; y++) {
    for (let x = 1; x < width; x++) {
      colProf[x] += Math.abs(gray[y * width + x] - gray[y * width + x - 1]);
    }
  }
  for (let y = 1; y < height; y++) {
    for (let x = 0; x < width; x++) {
      rowProf[y] += Math.abs(gray[y * width + x] - gray[(y - 1) * width + x]);
    }
  }

  let stepX = pixelSize > 0 ? pixelSize : detectAxisStep(colProf);
  let stepY = pixelSize > 0 ? pixelSize : detectAxisStep(rowProf);

  if (!stepX && !stepY) {
    stepX = Math.max(1, Math.round(width / 32));
    stepY = Math.max(1, Math.round(height / 32));
  } else if (!stepX) {
    stepX = stepY;
  } else if (!stepY) {
    stepY = stepX;
  } else {
    const ratio = Math.max(stepX / stepY, stepY / stepX);
    if (ratio > maxStepRatio) {
      const avg = (stepX + stepY) / 2;
      stepX = avg;
      stepY = avg;
    }
  }

  // Stage 3: Grid cuts
  const xCuts = pixelSize > 0
    ? Array.from({ length: Math.round(width / pixelSize) + 1 }, (_, i) => Math.min(width, Math.round(i * pixelSize)))
    : walkCuts(colProf, width, stepX);
  const yCuts = pixelSize > 0
    ? Array.from({ length: Math.round(height / pixelSize) + 1 }, (_, i) => Math.min(height, Math.round(i * pixelSize)))
    : walkCuts(rowProf, height, stepY);

  const outW = xCuts.length - 1;
  const outH = yCuts.length - 1;
  const outRgba = new Uint8Array(outW * outH * 4);

  // Stage 4: Majority-vote cell resampling
  for (let cy = 0; cy < outH; cy++) {
    const y0 = yCuts[cy];
    const y1 = yCuts[cy + 1];
    for (let cx = 0; cx < outW; cx++) {
      const x0 = xCuts[cx];
      const x1 = xCuts[cx + 1];
      const counts = new Map();
      let bestKey = 0;
      let bestCount = -1;
      for (let y = y0; y < y1; y++) {
        for (let x = x0; x < x1; x++) {
          const idx = (y * width + x) * 4;
          const a = quantized[idx + 3] < 128 ? 0 : 255;
          const key = a === 0 ? 0 : ((quantized[idx] << 16) | (quantized[idx + 1] << 8) | quantized[idx + 2] | (1 << 24));
          const c = (counts.get(key) || 0) + 1;
          counts.set(key, c);
          if (c > bestCount) {
            bestCount = c;
            bestKey = key;
          }
        }
      }
      const dst = (cy * outW + cx) * 4;
      if (bestKey === 0) {
        outRgba[dst] = 0;
        outRgba[dst + 1] = 0;
        outRgba[dst + 2] = 0;
        outRgba[dst + 3] = 0;
      } else {
        outRgba[dst] = (bestKey >>> 16) & 0xff;
        outRgba[dst + 1] = (bestKey >>> 8) & 0xff;
        outRgba[dst + 2] = bestKey & 0xff;
        outRgba[dst + 3] = 255;
      }
    }
  }

  return {
    width: outW,
    height: outH,
    detectedStepX: stepX,
    detectedStepY: stepY,
    rgba: outRgba,
    png: encodePNG(outW, outH, outRgba),
  };
}
