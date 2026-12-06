import { encodePNG } from './png.js';
import { hexToRgba } from './pixel-grid.js';

/**
 * 100% Free 2D Architectural Structures, Trees, Props & RPG UI Asset Generator.
 * Produces crisp, shaded, outline-defined 2D game structures & props ready for tilemaps.
 */

function setPx(rgba, w, h, x, y, col) {
  if (x < 0 || y < 0 || x >= w || y >= h || col[3] === 0) return;
  const i = (y * w + x) * 4;
  if (col[3] === 255) {
    rgba[i] = col[0]; rgba[i + 1] = col[1]; rgba[i + 2] = col[2]; rgba[i + 3] = 255;
  } else {
    const sa = col[3] / 255;
    const da = rgba[i + 3] / 255;
    const oa = sa + da * (1 - sa);
    if (oa <= 0) return;
    rgba[i] = Math.round((col[0] * sa + rgba[i] * da * (1 - sa)) / oa);
    rgba[i + 1] = Math.round((col[1] * sa + rgba[i + 1] * da * (1 - sa)) / oa);
    rgba[i + 2] = Math.round((col[2] * sa + rgba[i + 2] * da * (1 - sa)) / oa);
    rgba[i + 3] = Math.round(oa * 255);
  }
}

function fillRect(rgba, w, h, x0, y0, rw, rh, col) {
  for (let y = y0; y < y0 + rh; y++) for (let x = x0; x < x0 + rw; x++) setPx(rgba, w, h, x, y, col);
}

function strokeRect(rgba, w, h, x0, y0, rw, rh, col) {
  for (let x = x0; x < x0 + rw; x++) { setPx(rgba, w, h, x, y0, col); setPx(rgba, w, h, x, y0 + rh - 1, col); }
  for (let y = y0; y < y0 + rh; y++) { setPx(rgba, w, h, x0, y, col); setPx(rgba, w, h, x0 + rw - 1, y, col); }
}

function fillDisc(rgba, w, h, cx, cy, r, col) {
  for (let y = Math.floor(cy - r); y <= Math.ceil(cy + r); y++) {
    for (let x = Math.floor(cx - r); x <= Math.ceil(cx + r); x++) {
      if ((x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r) setPx(rgba, w, h, x, y, col);
    }
  }
}

/**
 * 64x64 Medieval RPG Cottage (gable shingle roof, stone chimney, timber walls, glowing window, door, shadow).
 */
export function generateCottage() {
  const w = 64, h = 64;
  const rgba = new Uint8Array(w * h * 4);
  const C = {
    out: hexToRgba('#1b1926'),
    shadow: [20, 22, 34, 110],
    wall: hexToRgba('#e8dcc4'),
    wallShade: hexToRgba('#c2b295'),
    wood: hexToRgba('#7d4f32'),
    woodDark: hexToRgba('#54331f'),
    roof: hexToRgba('#b83b3b'),
    roofLight: hexToRgba('#d9574e'),
    roofDark: hexToRgba('#7a242b'),
    stone: hexToRgba('#7a8296'),
    stoneDark: hexToRgba('#525869'),
    winGlow: hexToRgba('#ffd966'),
    winHi: hexToRgba('#fff5c2'),
  };

  // Ground shadow
  fillRect(rgba, w, h, 8, 56, 50, 5, C.shadow);

  // Chimney
  fillRect(rgba, w, h, 44, 6, 9, 18, C.stone);
  fillRect(rgba, w, h, 44, 6, 9, 3, C.stoneDark);
  strokeRect(rgba, w, h, 44, 6, 9, 18, C.out);

  // Walls
  fillRect(rgba, w, h, 10, 30, 44, 28, C.wall);
  fillRect(rgba, w, h, 10, 30, 44, 4, C.wallShade); // Roof overhang shadow
  fillRect(rgba, w, h, 10, 52, 44, 6, C.stone);     // Stone foundation
  strokeRect(rgba, w, h, 10, 30, 44, 28, C.out);

  // Timber framing beams
  fillRect(rgba, w, h, 10, 30, 3, 22, C.wood);
  fillRect(rgba, w, h, 51, 30, 3, 22, C.wood);
  fillRect(rgba, w, h, 30, 30, 3, 22, C.wood);

  // Door
  fillRect(rgba, w, h, 16, 40, 11, 17, C.wood);
  fillRect(rgba, w, h, 18, 42, 7, 15, C.woodDark);
  strokeRect(rgba, w, h, 16, 40, 11, 17, C.out);
  setPx(rgba, w, h, 24, 49, C.winGlow); // Brass doorknob

  // Glowing Window
  fillRect(rgba, w, h, 37, 38, 10, 10, C.winGlow);
  fillRect(rgba, w, h, 38, 39, 3, 3, C.winHi);
  strokeRect(rgba, w, h, 37, 38, 10, 10, C.woodDark);
  fillRect(rgba, w, h, 41, 38, 2, 10, C.woodDark);
  fillRect(rgba, w, h, 37, 42, 10, 2, C.woodDark);

  // Stepped Shingled Gable Roof
  for (let row = 0; row < 22; row++) {
    const y = 10 + row;
    const inset = Math.max(0, 16 - Math.floor(row * 0.85));
    const x0 = 5 + inset;
    const x1 = 59 - inset;
    for (let x = x0; x < x1; x++) {
      const isBorder = x === x0 || x === x1 - 1 || row === 0 || row === 21;
      const isShingle = (row % 4 === 0) || ((x + (Math.floor(row / 4) * 3)) % 6 === 0);
      const col = isBorder ? C.out : (row < 4 ? C.roofLight : (isShingle ? C.roofDark : C.roof));
      setPx(rgba, w, h, x, y, col);
    }
  }

  return { name: 'medieval_cottage', width: w, height: h, rgba, png: encodePNG(w, h, rgba) };
}

/**
 * 48x64 Stone Watchtower with crenellations, arched iron gate, and red banner.
 */
export function generateWatchtower() {
  const w = 48, h = 64;
  const rgba = new Uint8Array(w * h * 4);
  const C = {
    out: hexToRgba('#181924'),
    shadow: [20, 22, 34, 110],
    stone: hexToRgba('#8b95ab'),
    stoneLight: hexToRgba('#b3bdd4'),
    stoneDark: hexToRgba('#586075'),
    gate: hexToRgba('#2b2538'),
    banner: hexToRgba('#d64045'),
    gold: hexToRgba('#f2c14e'),
  };

  fillRect(rgba, w, h, 8, 57, 34, 5, C.shadow);

  // Tower shaft
  fillRect(rgba, w, h, 11, 18, 26, 40, C.stone);
  fillRect(rgba, w, h, 11, 18, 5, 40, C.stoneLight);
  fillRect(rgba, w, h, 31, 18, 6, 40, C.stoneDark);
  // Brick lines
  for (let y = 24; y < 56; y += 6) {
    fillRect(rgba, w, h, 12, y, 24, 1, C.stoneDark);
  }
  strokeRect(rgba, w, h, 11, 18, 26, 40, C.out);

  // Top parapet + crenellations
  fillRect(rgba, w, h, 7, 11, 34, 9, C.stoneLight);
  strokeRect(rgba, w, h, 7, 11, 34, 9, C.out);
  for (const bx of [7, 16, 25, 34]) {
    fillRect(rgba, w, h, bx, 6, 7, 6, C.stoneLight);
    strokeRect(rgba, w, h, bx, 6, 7, 6, C.out);
  }

  // Banner
  fillRect(rgba, w, h, 20, 22, 8, 12, C.banner);
  fillRect(rgba, w, h, 23, 25, 2, 6, C.gold);
  strokeRect(rgba, w, h, 20, 22, 8, 12, C.out);

  // Arched Gate
  fillRect(rgba, w, h, 18, 44, 12, 14, C.gate);
  fillDisc(rgba, w, h, 24, 45, 5.5, C.gate);
  strokeRect(rgba, w, h, 18, 44, 12, 14, C.out);

  return { name: 'stone_watchtower', width: w, height: h, rgba, png: encodePNG(w, h, rgba) };
}

/**
 * 32x48 Layered Canopy RPG Tree (outline, lush canopy clusters, trunk, drop shadow).
 */
export function generateTree() {
  const w = 32, h = 48;
  const rgba = new Uint8Array(w * h * 4);
  const C = {
    out: hexToRgba('#14291b'),
    shadow: [18, 28, 22, 115],
    trunk: hexToRgba('#6e4427'),
    trunkDark: hexToRgba('#4a2b17'),
    leafDark: hexToRgba('#255c32'),
    leafMid: hexToRgba('#3d9442'),
    leafLight: hexToRgba('#78cc54'),
    leafHi: hexToRgba('#b8f078'),
  };

  fillDisc(rgba, w, h, 16, 42, 9, C.shadow);
  fillRect(rgba, w, h, 12, 28, 8, 15, C.trunk);
  fillRect(rgba, w, h, 17, 28, 3, 15, C.trunkDark);
  strokeRect(rgba, w, h, 12, 28, 8, 15, C.out);

  // Outer silhouette
  for (const [cx, cy, r] of [[16, 17, 12], [10, 21, 8], [22, 21, 8], [16, 11, 8]]) {
    fillDisc(rgba, w, h, cx, cy, r + 1.2, C.out);
  }
  for (const [cx, cy, r] of [[16, 17, 11], [10, 21, 7], [22, 21, 7], [16, 11, 7]]) {
    fillDisc(rgba, w, h, cx, cy, r, C.leafDark);
  }
  for (const [cx, cy, r] of [[15, 15, 9], [10, 19, 5.5], [21, 19, 5], [15, 10, 6]]) {
    fillDisc(rgba, w, h, cx, cy, r, C.leafMid);
  }
  for (const [cx, cy, r] of [[13, 12, 5], [9, 17, 3], [16, 9, 3.5]]) {
    fillDisc(rgba, w, h, cx, cy, r, C.leafLight);
  }
  fillDisc(rgba, w, h, 12, 10, 2.2, C.leafHi);

  return { name: 'oak_tree', width: w, height: h, rgba, png: encodePNG(w, h, rgba) };
}

/**
 * 24x24 Treasure Chest Prop & 96x28 RPG UI Health Bar Panel.
 */
export function generateTreasureChest() {
  const w = 24, h = 24;
  const rgba = new Uint8Array(w * h * 4);
  const C = {
    out: hexToRgba('#1b1420'),
    wood: hexToRgba('#8f542c'),
    woodDark: hexToRgba('#5e3419'),
    gold: hexToRgba('#f2c14e'),
    goldHi: hexToRgba('#fff2a6'),
  };
  fillRect(rgba, w, h, 3, 6, 18, 14, C.wood);
  fillRect(rgba, w, h, 3, 12, 18, 8, C.woodDark);
  strokeRect(rgba, w, h, 3, 6, 18, 14, C.out);
  fillRect(rgba, w, h, 4, 11, 16, 2, C.gold);
  fillRect(rgba, w, h, 10, 10, 4, 5, C.gold);
  fillRect(rgba, w, h, 11, 11, 2, 2, C.goldHi);
  strokeRect(rgba, w, h, 10, 10, 4, 5, C.out);
  return { name: 'treasure_chest', width: w, height: h, rgba, png: encodePNG(w, h, rgba) };
}

export function generateRpgHudBar() {
  const w = 96, h = 28;
  const rgba = new Uint8Array(w * h * 4);
  const C = {
    out: hexToRgba('#131621'),
    frame: hexToRgba('#3b4259'),
    frameHi: hexToRgba('#6d7899'),
    bg: hexToRgba('#1b1f2e'),
    hp: hexToRgba('#e63946'),
    hpHi: hexToRgba('#ff758f'),
    mp: hexToRgba('#3b82f6'),
    mpHi: hexToRgba('#93c5fd'),
  };
  fillRect(rgba, w, h, 1, 1, w - 2, h - 2, C.frame);
  strokeRect(rgba, w, h, 0, 0, w, h, C.out);
  strokeRect(rgba, w, h, 2, 2, w - 4, h - 4, C.frameHi);
  fillRect(rgba, w, h, 6, 6, 84, 7, C.bg);
  fillRect(rgba, w, h, 7, 7, 66, 5, C.hp);
  fillRect(rgba, w, h, 7, 7, 66, 2, C.hpHi);
  fillRect(rgba, w, h, 6, 15, 84, 7, C.bg);
  fillRect(rgba, w, h, 7, 16, 48, 5, C.mp);
  fillRect(rgba, w, h, 7, 16, 48, 2, C.mpHi);
  return { name: 'rpg_hud_bar', width: w, height: h, rgba, png: encodePNG(w, h, rgba) };
}
