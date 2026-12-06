import { packSpritesheet } from './png.js';

/**
 * 100% Free HD 2D VFX Spritesheet Generator (Slash, Explosion, Fireball, Heal Sparkle).
 * Renders crisp anti-aliased transparent RGBA frames ready for Unity, Godot, Unreal, or Phaser.
 */

function hash(n) {
  let x = Math.imul(n ^ 0x9e3779b9, 0x85ebca6b);
  x = Math.imul(x ^ (x >>> 13), 0xc2b2ae35);
  return ((x ^ (x >>> 16)) >>> 0) / 4294967296;
}

function addBlend(rgba, w, h, x, y, r, g, b, a) {
  if (x < 0 || y < 0 || x >= w || y >= h || a <= 0) return;
  const idx = (y * w + x) * 4;
  const sa = Math.min(1, a / 255);
  const da = rgba[idx + 3] / 255;
  const outA = Math.min(1, sa + da * (1 - sa));
  if (outA <= 0) return;
  rgba[idx] = Math.min(255, Math.round((r * sa + rgba[idx] * da * (1 - sa)) / outA));
  rgba[idx + 1] = Math.min(255, Math.round((g * sa + rgba[idx + 1] * da * (1 - sa)) / outA));
  rgba[idx + 2] = Math.min(255, Math.round((b * sa + rgba[idx + 2] * da * (1 - sa)) / outA));
  rgba[idx + 3] = Math.round(outA * 255);
}

function drawGlowCircle(rgba, w, h, cx, cy, radius, r, g, b, maxA = 255, hardness = 0.55) {
  const minX = Math.max(0, Math.floor(cx - radius - 1));
  const maxX = Math.min(w - 1, Math.ceil(cx + radius + 1));
  const minY = Math.max(0, Math.floor(cy - radius - 1));
  const maxY = Math.min(h - 1, Math.ceil(cy + radius + 1));
  for (let y = minY; y <= maxY; y++) {
    for (let x = minX; x <= maxX; x++) {
      const d = Math.hypot(x + 0.5 - cx, y + 0.5 - cy) / Math.max(0.01, radius);
      if (d < 1) {
        const falloff = d < hardness ? 1 : (1 - (d - hardness) / (1 - hardness));
        addBlend(rgba, w, h, x, y, r, g, b, Math.round(maxA * falloff * falloff));
      }
    }
  }
}

export function generateVFXSpritesheet({ effect = 'explosion', size = 96, frameCount = 6, fps = 14 } = {}) {
  const frames = [];
  const half = size / 2;

  for (let f = 0; f < frameCount; f++) {
    const t = f / Math.max(1, frameCount - 1);
    const rgba = new Uint8Array(size * size * 4);

    if (effect === 'explosion') {
      const env = Math.sin(Math.min(1, t) * Math.PI);
      // Outer smoke puffs
      for (let i = 0; i < 8; i++) {
        const ang = (i / 8) * Math.PI * 2 + hash(i * 11) * 0.4;
        const dist = (6 + t * 26) * (size / 96) * (0.7 + hash(i * 17) * 0.5);
        const rad = (10 + t * 14) * (size / 96);
        drawGlowCircle(rgba, size, size, half + Math.cos(ang) * dist, half + Math.sin(ang) * dist, rad, 55, 50, 62, Math.round(210 * (1 - t * 0.6)), 0.45);
      }
      // Mid orange fireballs
      for (let i = 0; i < 6; i++) {
        const ang = (i / 6) * Math.PI * 2 + 0.3;
        const dist = (3 + t * 16) * (size / 96);
        const rad = (16 * env + 4) * (size / 96);
        drawGlowCircle(rgba, size, size, half + Math.cos(ang) * dist, half + Math.sin(ang) * dist, rad, 255, 110, 30, Math.round(240 * env), 0.5);
      }
      // Hot yellow-white core
      drawGlowCircle(rgba, size, size, half, half, (20 * (1 - t * 0.7)) * (size / 96), 255, 245, 160, Math.round(255 * (1 - t * 0.5)), 0.6);
    } else if (effect === 'slash') {
      const startA = -2.3 + t * 1.4;
      const endA = -1.6 + Math.min(1, t * 1.5) * 3.2;
      const alpha = Math.sin(Math.min(1, t) * Math.PI);
      const rad = size * 0.34;
      const steps = 48;
      for (let s = 0; s <= steps; s++) {
        const u = s / steps;
        const a = startA + u * (endA - startA);
        const cx = half * 0.85 + Math.cos(a) * rad;
        const cy = half + Math.sin(a) * rad;
        const thick = (3 + Math.sin(u * Math.PI) * 10) * (1 - t * 0.4) * (size / 96);
        drawGlowCircle(rgba, size, size, cx, cy, thick * 1.3, 56, 189, 248, Math.round(220 * alpha), 0.4);
        drawGlowCircle(rgba, size, size, cx, cy, thick * 0.55, 255, 255, 255, Math.round(255 * alpha), 0.7);
      }
    } else {
      // Heal / Magic Sparkle
      const env = Math.sin(t * Math.PI);
      drawGlowCircle(rgba, size, size, half, half, size * 0.25 * (0.4 + env * 0.6), 74, 222, 128, Math.round(160 * env), 0.3);
      for (let i = 0; i < 10; i++) {
        const ang = hash(i * 23) * Math.PI * 2;
        const dist = (6 + hash(i * 37) * 26) * (size / 96);
        const yLift = -t * 22 * (size / 96);
        const cx = half + Math.cos(ang) * dist;
        const cy = half + Math.sin(ang) * dist * 0.6 + yLift + 10;
        drawGlowCircle(rgba, size, size, cx, cy, (3.5 * env + 1) * (size / 96), 220, 255, 230, Math.round(255 * env), 0.6);
      }
    }

    frames.push({ width: size, height: size, rgba });
  }

  return packSpritesheet(frames, { cols: frameCount, name: `vfx_${effect}`, fps, loop: false });
}
