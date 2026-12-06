import { encodePNG } from './png.js';
import { generateWangTileset, renderWangMap } from './autotile.js';
import { generateCottage, generateWatchtower, generateTree, generateTreasureChest } from './structures.js';
import { compilePixelGrid, PRESET_SLIME_FRAMES, PRESET_KNIGHT } from './pixel-grid.js';

/**
 * Blit an RGBA sprite onto a destination RGBA canvas with alpha blending.
 */
export function blitRgba(dst, dstW, dstH, src, srcW, srcH, dx, dy) {
  for (let y = 0; y < srcH; y++) {
    const ty = dy + y;
    if (ty < 0 || ty >= dstH) continue;
    for (let x = 0; x < srcW; x++) {
      const tx = dx + x;
      if (tx < 0 || tx >= dstW) continue;
      const si = (y * srcW + x) * 4;
      const a = src[si + 3];
      if (a === 0) continue;
      const di = (ty * dstW + tx) * 4;
      if (a === 255) {
        dst[di] = src[si]; dst[di + 1] = src[si + 1]; dst[di + 2] = src[si + 2]; dst[di + 3] = 255;
      } else {
        const sa = a / 255;
        dst[di] = Math.round(src[si] * sa + dst[di] * (1 - sa));
        dst[di + 1] = Math.round(src[si + 1] * sa + dst[di + 1] * (1 - sa));
        dst[di + 2] = Math.round(src[si + 2] * sa + dst[di + 2] * (1 - sa));
        dst[di + 3] = 255;
      }
    }
  }
}

/**
 * Generate a complete multi-layer 2D RPG Village Level combining:
 *   - Seamless 16-tile Dual-Grid Wang Meadow terrain
 *   - Placed Structures (Medieval Cottages, Stone Watchtower, Oak Trees)
 *   - Placed Props & Entities (Treasure Chest, Hero Knight, Green Slimes)
 *   - Complete Sprite Fusion / Tiled / Godot-compatible mapData with collisions & JSON attributes!
 */
export function generateVillageLevel() {
  const wang = generateWangTileset({ tileSize: 16, biome: 'meadow' });
  const terrainBool = [
    [true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true],
    [true, true, true, true, true, true, true, false, false, false, true, true, true, true, true, true, true],
    [true, true, true, true, true, true, false, false, false, false, true, true, true, true, true, true, true],
    [true, true, true, true, true, true, false, false, true, true, true, true, true, true, true, true, true],
    [true, true, true, true, false, false, false, false, true, true, true, true, true, true, true, true, true],
    [true, true, false, false, false, false, false, false, false, false, false, false, true, true, true, true, true],
    [true, false, false, false, false, false, false, false, false, false, false, false, false, false, true, true, true],
    [true, true, true, true, true, false, false, true, true, true, true, false, false, false, true, true, true],
    [true, true, true, true, true, false, false, true, true, true, true, true, false, false, true, true, true],
    [true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true],
    [true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true, true],
  ];

  const baseMap = renderWangMap(terrainBool, wang);
  const rgba = new Uint8Array(baseMap.rgba);
  const { width, height } = baseMap;

  const cottage = generateCottage();
  const tower = generateWatchtower();
  const tree = generateTree();
  const chest = generateTreasureChest();
  const knight = compilePixelGrid(PRESET_KNIGHT);
  const slime = compilePixelGrid(PRESET_SLIME_FRAMES[0]);

  const placements = [
    // Trees framing the clearing
    { asset: tree, x: 8, y: 4, kind: 'structure', collider: true },
    { asset: tree, x: 214, y: 8, kind: 'structure', collider: true },
    { asset: tree, x: 184, y: 102, kind: 'structure', collider: true },
    { asset: tree, x: 218, y: 96, kind: 'structure', collider: true },
    // Village buildings
    { asset: cottage, x: 26, y: 20, kind: 'structure', collider: true, attrs: { building: 'inn', enterable: true } },
    { asset: tower, x: 158, y: 12, kind: 'structure', collider: true, attrs: { building: 'watchtower', garrison: 3 } },
    // Props & Entities
    { asset: chest, x: 122, y: 46, kind: 'prop', collider: true, attrs: { loot: ['gold_50', 'health_potion'] } },
    { asset: knight, x: 108, y: 86, kind: 'entity', collider: false, attrs: { entity: 'player_spawn' } },
    { asset: slime, x: 170, y: 92, kind: 'entity', collider: false, attrs: { entity: 'slime', hp: 20 } },
    { asset: slime, x: 48, y: 112, kind: 'entity', collider: false, attrs: { entity: 'slime', hp: 20 } },
  ];

  // Y-sort by bottom edge so trees/buildings/characters overlap with proper 2.5D depth
  placements.sort((a, b) => (a.y + a.asset.height) - (b.y + b.asset.height));
  for (const p of placements) {
    blitRgba(rgba, width, height, p.asset.rgba, p.asset.width, p.asset.height, p.x, p.y);
  }

  const mapData = {
    tileSize: 16,
    mapWidth: baseMap.mapData.mapWidth,
    mapHeight: baseMap.mapData.mapHeight,
    layers: [
      baseMap.mapData.layers[0],
      {
        name: 'StructuresAndProps',
        collider: true,
        tiles: placements.filter((p) => p.collider).map((p, idx) => ({
          id: String(idx),
          x: Math.floor(p.x / 16),
          y: Math.floor(p.y / 16),
          attributes: { asset: p.asset.name, ...(p.attrs || {}) },
        })),
      },
      {
        name: 'Entities',
        collider: false,
        tiles: placements.filter((p) => !p.collider).map((p, idx) => ({
          id: String(idx),
          x: Math.floor(p.x / 16),
          y: Math.floor(p.y / 16),
          attributes: p.attrs || {},
        })),
      },
    ],
  };

  return { width, height, rgba, png: encodePNG(width, height, rgba), mapData };
}
