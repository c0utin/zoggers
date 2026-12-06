import fs from 'node:fs';
import path from 'node:path';
import { encodePNG, upscaleNearest } from '../src/core/png.js';
import { generateCutoutSpritesheet } from '../src/core/cutout-rig.js';
import { generateVFXSpritesheet } from '../src/core/vfx.js';
import { generateSFX, generateChiptuneLoop } from '../src/core/audio.js';
import { generateCottage, generateWatchtower, generateTree, generateTreasureChest, generateRpgHudBar } from '../src/core/structures.js';
import { generateVillageLevel, blitRgba } from '../src/core/world-map.js';
import { exportSpriteFusionJSON, exportGodot4, exportGodot4SpriteFrames, exportUnitySpriteMeta } from '../src/core/exporters.js';

const outDir = path.resolve('samples');
const audioDir = path.join(outDir, 'audio');
fs.mkdirSync(audioDir, { recursive: true });

// 1. Showcase A: 2D Animations & VFX Sheet (Hero Attack + Explosion + Cyan Slash on dark studio board)
const heroAttack = generateCutoutSpritesheet({ animation: 'attack', frameCount: 6, size: 96, fps: 12 });
const explosion = generateVFXSpritesheet({ effect: 'explosion', size: 96, frameCount: 6 });
const slash = generateVFXSpritesheet({ effect: 'slash', size: 96, frameCount: 6 });

const animW = 96 * 6;
const animH = 96 * 3;
const animBoard = new Uint8Array(animW * animH * 4);
for (let i = 0; i < animBoard.length; i += 4) {
  animBoard[i] = 18; animBoard[i + 1] = 21; animBoard[i + 2] = 31; animBoard[i + 3] = 255;
}
// Blit 6 hero frames on row 0, explosion on row 1, slash on row 2
for (let f = 0; f < 6; f++) {
  const srcCol = f % heroAttack.atlas.columns;
  const srcRow = Math.floor(f / heroAttack.atlas.columns);
  for (let y = 0; y < 96; y++) {
    for (let x = 0; x < 96; x++) {
      const si = ((srcRow * 96 + y) * heroAttack.width + (srcCol * 96 + x)) * 4;
      const a = heroAttack.rgba[si + 3];
      if (a > 0) {
        const di = (y * animW + (f * 96 + x)) * 4;
        const sa = a / 255;
        animBoard[di] = Math.round(heroAttack.rgba[si] * sa + animBoard[di] * (1 - sa));
        animBoard[di + 1] = Math.round(heroAttack.rgba[si + 1] * sa + animBoard[di + 1] * (1 - sa));
        animBoard[di + 2] = Math.round(heroAttack.rgba[si + 2] * sa + animBoard[di + 2] * (1 - sa));
      }
    }
  }
}
blitRgba(animBoard, animW, animH, explosion.rgba, explosion.width, explosion.height, 0, 96);
blitRgba(animBoard, animW, animH, slash.rgba, slash.width, slash.height, 0, 192);
fs.writeFileSync(path.join(outDir, 'showcase_animations_vfx.png'), encodePNG(animW, animH, animBoard));
fs.writeFileSync(path.join(outDir, 'hero_attack.tres'), exportGodot4SpriteFrames(heroAttack.atlas));
fs.writeFileSync(path.join(outDir, 'hero_attack.png.meta'), exportUnitySpriteMeta(heroAttack.atlas, { pixelsPerUnit: 96 }));

// 2. Showcase B: Architectural Structures, Trees, Props & RPG HUD (upscaled 3x for crisp inspection)
const cottage = generateCottage();
const tower = generateWatchtower();
const tree = generateTree();
const chest = generateTreasureChest();
const hud = generateRpgHudBar();

const stW = 220, stH = 112;
const stBoard = new Uint8Array(stW * stH * 4);
for (let i = 0; i < stBoard.length; i += 4) {
  stBoard[i] = 24; stBoard[i + 1] = 29; stBoard[i + 2] = 42; stBoard[i + 3] = 255;
}
blitRgba(stBoard, stW, stH, cottage.rgba, cottage.width, cottage.height, 10, 12);
blitRgba(stBoard, stW, stH, tower.rgba, tower.width, tower.height, 84, 12);
blitRgba(stBoard, stW, stH, tree.rgba, tree.width, tree.height, 142, 24);
blitRgba(stBoard, stW, stH, chest.rgba, chest.width, chest.height, 184, 46);
blitRgba(stBoard, stW, stH, hud.rgba, hud.width, hud.height, 62, 80);
const stUp = upscaleNearest(stW, stH, stBoard, 3);
fs.writeFileSync(path.join(outDir, 'showcase_structures_assets.png'), encodePNG(stUp.width, stUp.height, stUp.rgba));

// 3. Showcase C: Complete Y-Sorted RPG Village Map (upscaled 3x) + Engine Map Exports
const village = generateVillageLevel();
const vUp = upscaleNearest(village.width, village.height, village.rgba, 3);
fs.writeFileSync(path.join(outDir, 'showcase_village_map.png'), encodePNG(vUp.width, vUp.height, vUp.rgba));
fs.writeFileSync(path.join(outDir, 'village_map.json'), exportSpriteFusionJSON(village.mapData));
const godotFiles = exportGodot4(village.mapData);
fs.writeFileSync(path.join(outDir, 'village_tileset.tres'), godotFiles['tileset.tres']);
fs.writeFileSync(path.join(outDir, 'village_level.tscn'), godotFiles['level.tscn']);

// 4. Showcase D: Playable WAV Audio Pack (6 SFX + Looping 16-bit Adventure BGM)
for (const preset of ['coin', 'jump', 'sword_slash', 'hit', 'explosion', 'level_up']) {
  const sfx = generateSFX(preset);
  fs.writeFileSync(path.join(audioDir, `sfx_${preset}.wav`), sfx.wav);
}
const bgm = generateChiptuneLoop({ bpm: 128, bars: 2 });
fs.writeFileSync(path.join(audioDir, 'bgm_adventure_loop.wav'), bgm.wav);

console.log('Generated complete HyperSprites v2 showcase (2D animations, VFX, structures, map, audio) in:', outDir);
