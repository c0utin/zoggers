import { encodePNG, packSpritesheet } from './png.js';
import { hexToRgba } from './pixel-grid.js';

function hash2d(x, y, seed = 1337) {
  let h = Math.imul(x, 374761393) + Math.imul(y, 668265263) + Math.imul(seed, 1442695041);
  h = (h ^ (h >>> 13)) * 1274126177;
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}

/**
 * Sprite Fusion-style 3x3 Autotile Rule Solver.
 */
export class Autotile3x3Layer {
  constructor({ name = 'Terrain', collider = true, defaultVariants = [{ tileId: '0', weight: 1 }], rules = [], seed = 42 } = {}) {
    this.name = name;
    this.collider = collider;
    this.defaultVariants = defaultVariants;
    this.rules = rules;
    this.seed = seed;
    this.occupied = new Set();
    this.resolved = new Map();
  }

  key(x, y) { return `${x},${y}`; }
  has(x, y) { return this.occupied.has(this.key(x, y)); }

  setCell(x, y, present = true) {
    const k = this.key(x, y);
    if (present) this.occupied.add(k);
    else {
      this.occupied.delete(k);
      this.resolved.delete(k);
    }
    this.recomputeArea(x, y);
  }

  recomputeArea(cx, cy) {
    for (let dy = -1; dy <= 1; dy++) {
      for (let dx = -1; dx <= 1; dx++) {
        const nx = cx + dx;
        const ny = cy + dy;
        if (this.has(nx, ny)) {
          this.resolved.set(this.key(nx, ny), this.resolveCell(nx, ny));
        }
      }
    }
  }

  resolveCell(x, y) {
    for (const rule of this.rules) {
      let match = true;
      for (let i = 0; i < 9; i++) {
        const req = rule.pattern[i];
        if (!req || req === 'ignored') continue;
        const dx = (i % 3) - 1;
        const dy = Math.floor(i / 3) - 1;
        const exists = this.has(x + dx, y + dy);
        if (req === 'required' && !exists) { match = false; break; }
        if (req === 'empty' && exists) { match = false; break; }
      }
      if (match) return this.pickWeighted(rule.variants, x, y);
    }
    return this.pickWeighted(this.defaultVariants, x, y);
  }

  pickWeighted(variants, x, y) {
    if (!variants || variants.length === 0) return '0';
    if (variants.length === 1) return variants[0].tileId;
    const total = variants.reduce((acc, v) => acc + (v.weight ?? 1), 0);
    let r = hash2d(x, y, this.seed) * total;
    for (const v of variants) {
      r -= (v.weight ?? 1);
      if (r <= 0) return v.tileId;
    }
    return variants[variants.length - 1].tileId;
  }

  toLayerExport() {
    const tiles = [];
    for (const [k, id] of this.resolved.entries()) {
      const [x, y] = k.split(',').map(Number);
      tiles.push({ id, x, y });
    }
    return { name: this.name, collider: this.collider, tiles };
  }
}

/**
 * SpriteForge-style 16-tile Dual-Grid Wang Tileset Generator.
 * Clean pixel-art clusters (zero orphan noise dots, crisp shaded rims, hand-crafted grass tufts & pebbles).
 */
export function generateWangTileset({ tileSize = 16, biome = 'meadow', seed = 101 } = {}) {
  const palettes = {
    meadow: {
      baseDark: '#6b452d',
      baseMid: '#8a5d3b',
      baseLight: '#a6744c',
      edgeOutline: '#1d3d22',
      topShadow: '#347a3c',
      topMid: '#52b34d',
      topLight: '#85db5e',
      accent: '#c2f578',
    },
    snow: {
      baseDark: '#3f495e',
      baseMid: '#586682',
      baseLight: '#7686a6',
      edgeOutline: '#4c6d99',
      topShadow: '#9cc2e6',
      topMid: '#d4ecfc',
      topLight: '#f0f9ff',
      accent: '#ffffff',
    },
    dungeon: {
      baseDark: '#16141f',
      baseMid: '#242133',
      baseLight: '#332f47',
      edgeOutline: '#12101a',
      topShadow: '#494563',
      topMid: '#686487',
      topLight: '#8e8ab0',
      accent: '#b7b3d6',
    },
  };

  const p = palettes[biome] || palettes.meadow;
  const C = Object.fromEntries(Object.entries(p).map(([k, hex]) => [k, hexToRgba(hex)]));

  const frames = [];

  for (let mask = 0; mask < 16; mask++) {
    const nw = (mask & 1) ? 1 : 0;
    const ne = (mask & 2) ? 1 : 0;
    const sw = (mask & 4) ? 1 : 0;
    const se = (mask & 8) ? 1 : 0;

    // Smooth monotonic field (zero orphan single-pixel noise!)
    const inside = new Uint8Array(tileSize * tileSize);
    for (let y = 0; y < tileSize; y++) {
      const v = (y + 0.5) / tileSize;
      for (let x = 0; x < tileSize; x++) {
        const u = (x + 0.5) / tileSize;
        const top = nw * (1 - u) + ne * u;
        const bot = sw * (1 - u) + se * u;
        const val = top * (1 - v) + bot * v;
        inside[y * tileSize + x] = val >= 0.5 ? 1 : 0;
      }
    }

    const rgba = new Uint8Array(tileSize * tileSize * 4);
    for (let y = 0; y < tileSize; y++) {
      for (let x = 0; x < tileSize; x++) {
        const i = y * tileSize + x;
        const isIn = inside[i] === 1;
        let col;

        if (isIn) {
          const outL = x > 0 && !inside[y * tileSize + (x - 1)];
          const outR = x < tileSize - 1 && !inside[y * tileSize + (x + 1)];
          const outU = y > 0 && !inside[(y - 1) * tileSize + x];
          const outD = y < tileSize - 1 && !inside[(y + 1) * tileSize + x];
          const outD2 = y < tileSize - 2 && !inside[(y + 2) * tileSize + x];

          if (outD) {
            col = C.edgeOutline;
          } else if (outD2 || outL || outR) {
            col = C.topShadow;
          } else if (outU) {
            col = C.topLight;
          } else {
            // Calm, clean SNES-style midtone with structured 2-3px grass tuft clusters
            const cx = x % 8;
            const cy = y % 8;
            const isTuftLight = (cx === 2 && cy === 2) || (cx === 3 && cy === 1) || (cx === 6 && cy === 6);
            const isTuftShadow = (cx === 2 && cy === 3) || (cx === 3 && cy === 2) || (cx === 6 && cy === 7);
            const isAccent = (x === 3 && y === 1) || (x === 11 && y === 10);
            if (isAccent && mask === 15) col = C.accent;
            else if (isTuftLight) col = C.topLight;
            else if (isTuftShadow) col = C.topShadow;
            else col = C.topMid;
          }
        } else {
          // Clean dirt ground with soft drop shadow beneath grass & subtle 2px pebbles
          const grassAbove = y > 0 && inside[(y - 1) * tileSize + x] === 1;
          const pebbleLight = (x === 4 && y === 5) || (x === 11 && y === 12);
          const pebbleDark = (x === 4 && y === 6) || (x === 5 && y === 5) || (x === 11 && y === 13);
          if (grassAbove) col = C.baseDark;
          else if (pebbleLight) col = C.baseLight;
          else if (pebbleDark) col = C.baseDark;
          else col = C.baseMid;
        }

        const idx = i * 4;
        rgba[idx] = col[0];
        rgba[idx + 1] = col[1];
        rgba[idx + 2] = col[2];
        rgba[idx + 3] = 255;
      }
    }
    frames.push({ width: tileSize, height: tileSize, rgba, mask });
  }

  const sheet = packSpritesheet(frames, { cols: 4, name: `${biome}_wang`, fps: 1, loop: false });
  return {
    tileSize,
    biome,
    frames,
    sheet,
    lookupRule: 'Dual-grid 4-bit corner mask: NW=1, NE=2, SW=4, SE=8 (tile 15 = full fill)',
  };
}

export function renderWangMap(gridBool, wangTileset) {
  const mapH = gridBool.length;
  const mapW = gridBool[0].length;
  const ts = wangTileset.tileSize;
  const outW = (mapW - 1) * ts;
  const outH = (mapH - 1) * ts;
  const rgba = new Uint8Array(outW * outH * 4);
  const placements = [];

  for (let y = 0; y < mapH - 1; y++) {
    for (let x = 0; x < mapW - 1; x++) {
      const nw = gridBool[y][x] ? 1 : 0;
      const ne = gridBool[y][x + 1] ? 2 : 0;
      const sw = gridBool[y + 1][x] ? 4 : 0;
      const se = gridBool[y + 1][x + 1] ? 8 : 0;
      const mask = nw | ne | sw | se;
      const tile = wangTileset.frames[mask];
      placements.push({ id: String(mask), x, y });

      for (let py = 0; py < ts; py++) {
        for (let px = 0; px < ts; px++) {
          const sIdx = (py * ts + px) * 4;
          const dIdx = ((y * ts + py) * outW + (x * ts + px)) * 4;
          rgba[dIdx] = tile.rgba[sIdx];
          rgba[dIdx + 1] = tile.rgba[sIdx + 1];
          rgba[dIdx + 2] = tile.rgba[sIdx + 2];
          rgba[dIdx + 3] = tile.rgba[sIdx + 3];
        }
      }
    }
  }

  return {
    width: outW,
    height: outH,
    rgba,
    png: encodePNG(outW, outH, rgba),
    mapData: {
      tileSize: ts,
      mapWidth: mapW - 1,
      mapHeight: mapH - 1,
      layers: [{ name: 'Terrain', collider: false, tiles: placements }],
    },
  };
}
