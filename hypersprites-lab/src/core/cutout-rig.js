import { encodePNG, packSpritesheet } from './png.js';
import { hexToRgba } from './pixel-grid.js';

/**
 * 100% Free 2D Non-Pixel-Art (Cel-Shaded / Vector Cutout) Skeletal Animator.
 * Renders crisp anti-aliased 2D character animation frames (Idle, Walk, Run, Jump, Attack)
 * into transparent RGBA PNG spritesheets + AutoSprite-style JSON atlases with zero GPU or API cost.
 */

function blendPixel(rgba, w, h, x, y, r, g, b, a) {
  if (x < 0 || y < 0 || x >= w || y >= h || a <= 0) return;
  const idx = (y * w + x) * 4;
  const sa = a / 255;
  const da = rgba[idx + 3] / 255;
  const outA = sa + da * (1 - sa);
  if (outA <= 0) return;
  rgba[idx] = Math.round((r * sa + rgba[idx] * da * (1 - sa)) / outA);
  rgba[idx + 1] = Math.round((g * sa + rgba[idx + 1] * da * (1 - sa)) / outA);
  rgba[idx + 2] = Math.round((b * sa + rgba[idx + 2] * da * (1 - sa)) / outA);
  rgba[idx + 3] = Math.round(outA * 255);
}

function drawCapsule(rgba, w, h, x1, y1, x2, y2, radius, fillHex, outlineHex, outlineW = 2.2) {
  const fill = hexToRgba(fillHex);
  const out = hexToRgba(outlineHex);
  const pad = Math.ceil(radius + outlineW + 2);
  const minX = Math.max(0, Math.floor(Math.min(x1, x2) - pad));
  const maxX = Math.min(w - 1, Math.ceil(Math.max(x1, x2) + pad));
  const minY = Math.max(0, Math.floor(Math.min(y1, y2) - pad));
  const maxY = Math.min(h - 1, Math.ceil(Math.max(y1, y2) + pad));

  const dx = x2 - x1;
  const dy = y2 - y1;
  const lenSq = dx * dx + dy * dy;

  for (let y = minY; y <= maxY; y++) {
    for (let x = minX; x <= maxX; x++) {
      const px = x + 0.5;
      const py = y + 0.5;
      let t = lenSq > 0 ? ((px - x1) * dx + (py - y1) * dy) / lenSq : 0;
      t = Math.max(0, Math.min(1, t));
      const cx = x1 + t * dx;
      const cy = y1 + t * dy;
      const d = Math.hypot(px - cx, py - cy);

      if (d <= radius) {
        // Cel-shaded highlight on top-left side
        const shade = (px - cx) + (py - cy) < -radius * 0.25 ? 1.12 : ((px - cx) + (py - cy) > radius * 0.35 ? 0.82 : 1.0);
        blendPixel(rgba, w, h, x, y, Math.min(255, fill[0] * shade), Math.min(255, fill[1] * shade), Math.min(255, fill[2] * shade), 255);
      } else if (d <= radius + outlineW) {
        const edgeAlpha = d > radius + outlineW - 1 ? Math.round((radius + outlineW - d) * 255) : 255;
        blendPixel(rgba, w, h, x, y, out[0], out[1], out[2], edgeAlpha);
      }
    }
  }
}

export function evaluatePose(animation, t) {
  const s = Math.sin(t * Math.PI * 2);
  const c = Math.cos(t * Math.PI * 2);
  if (animation === 'idle') {
    return { bobY: s * 2.5, lean: 0.04, lLeg: 0.12, rLeg: -0.12, lArm: 0.2 + s * 0.08, rArm: -0.25 - s * 0.08, sword: -0.6 + s * 0.06 };
  }
  if (animation === 'run') {
    return { bobY: -Math.abs(s) * 6, lean: 0.24, lLeg: s * 0.85, rLeg: -s * 0.85, lArm: -s * 0.75, rArm: s * 0.75, sword: -0.9 + c * 0.2 };
  }
  if (animation === 'jump') {
    const arc = Math.sin(t * Math.PI);
    return { bobY: -arc * 18, lean: 0.1, lLeg: -0.35 * arc, rLeg: 0.45 * arc, lArm: -0.9 * arc, rArm: -0.8 * arc, sword: -1.1 };
  }
  if (animation === 'attack') {
    const swing = Math.sin(t * Math.PI);
    return { bobY: -swing * 3, lean: 0.15 + swing * 0.2, lLeg: 0.35, rLeg: -0.4, lArm: -0.3, rArm: -1.3 + swing * 2.4, sword: -1.6 + swing * 3.1 };
  }
  // default: walk
  return { bobY: -Math.abs(s) * 3.5, lean: 0.1, lLeg: s * 0.55, rLeg: -s * 0.55, lArm: -s * 0.45, rArm: s * 0.45, sword: -0.7 + s * 0.15 };
}

export function renderCutoutFrame({
  size = 128,
  animation = 'walk',
  t = 0,
  colors = {
    outline: '#161824',
    cloak: '#d64550',
    armor: '#dfe7f5',
    armorDark: '#8c99b3',
    skin: '#f7d5b5',
    blade: '#7bdff2',
    hilt: '#f2b84b',
  },
} = {}) {
  const rgba = new Uint8Array(size * size * 4);
  const scale = size / 128;
  const pose = evaluatePose(animation, t);

  const hipX = size * 0.5;
  const hipY = size * 0.62 + pose.bobY * scale;
  const shX = hipX + Math.sin(pose.lean) * 20 * scale;
  const shY = hipY - Math.cos(pose.lean) * 20 * scale;

  const limb = (ox, oy, ang, len) => [ox + Math.sin(ang) * len * scale, oy + Math.cos(ang) * len * scale];

  // Ground shadow
  drawCapsule(rgba, size, size, size * 0.38, size * 0.90, size * 0.62, size * 0.90, 4 * scale, '#161824', '#161824', 0);

  // Back leg & back arm
  const [blx, bly] = limb(hipX, hipY, pose.rLeg, 24);
  drawCapsule(rgba, size, size, hipX, hipY, blx, bly, 5.5 * scale, colors.armorDark, colors.outline, 2.2 * scale);

  const [bax, bay] = limb(shX, shY, pose.lArm, 20);
  drawCapsule(rgba, size, size, shX, shY, bax, bay, 4.5 * scale, colors.armorDark, colors.outline, 2.2 * scale);

  // Flowing cloak
  drawCapsule(rgba, size, size, shX - 4 * scale, shY + 2 * scale, hipX - 16 * scale - pose.lean * 20 * scale, hipY + 12 * scale, 9 * scale, colors.cloak, colors.outline, 2.2 * scale);

  // Torso
  drawCapsule(rgba, size, size, hipX, hipY, shX, shY, 10 * scale, colors.armor, colors.outline, 2.4 * scale);

  // Front leg
  const [flx, fly] = limb(hipX, hipY, pose.lLeg, 24);
  drawCapsule(rgba, size, size, hipX, hipY, flx, fly, 6 * scale, colors.armor, colors.outline, 2.2 * scale);

  // Head + Scarf/Plume
  const headX = shX + Math.sin(pose.lean) * 14 * scale;
  const headY = shY - 14 * scale;
  drawCapsule(rgba, size, size, headX - 8 * scale, headY - 10 * scale, headX + 4 * scale, headY - 12 * scale, 5 * scale, colors.cloak, colors.outline, 2 * scale);
  drawCapsule(rgba, size, size, headX, headY, headX + 1, headY, 12 * scale, colors.armor, colors.outline, 2.4 * scale);
  // Visor eye
  drawCapsule(rgba, size, size, headX + 4 * scale, headY - 1 * scale, headX + 9 * scale, headY - 1 * scale, 2.6 * scale, colors.outline, colors.outline, 0);

  // Front arm + Sword
  const [fax, fay] = limb(shX, shY, pose.rArm, 19);
  drawCapsule(rgba, size, size, shX, shY, fax, fay, 5 * scale, colors.armor, colors.outline, 2.2 * scale);
  const [swX, swY] = limb(fax, fay, pose.sword, 28);
  drawCapsule(rgba, size, size, fax, fay, swX, swY, 3.2 * scale, colors.blade, colors.outline, 2 * scale);
  drawCapsule(rgba, size, size, fax, fay, fax + 2, fay, 4 * scale, colors.hilt, colors.outline, 1.5 * scale);

  return { width: size, height: size, rgba };
}

export function generateCutoutSpritesheet({ animation = 'walk', frameCount = 8, size = 128, fps = 12, colors } = {}) {
  const frames = [];
  for (let i = 0; i < frameCount; i++) {
    frames.push(renderCutoutFrame({ size, animation, t: i / frameCount, colors }));
  }
  return packSpritesheet(frames, { cols: Math.min(frameCount, 4), name: `hero_${animation}`, fps, loop: animation !== 'jump' });
}

export { encodePNG };
