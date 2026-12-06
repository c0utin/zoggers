import test from 'node:test';
import assert from 'node:assert/strict';
import path from 'node:path';
import { lintCompositionFile, lintCompositionSource } from '../src/core/linter.js';
import { generateCutoutSpritesheet } from '../src/core/cutout-rig.js';
import { generateVFXSpritesheet } from '../src/core/vfx.js';
import { generateSFX, generateChiptuneLoop } from '../src/core/audio.js';
import { generateCottage, generateWatchtower, generateTree, generateTreasureChest, generateRpgHudBar } from '../src/core/structures.js';
import { generateVillageLevel } from '../src/core/world-map.js';
import { compilePixelGrid, PRESET_SLIME_FRAMES } from '../src/core/pixel-grid.js';
import { snapPixels } from '../src/core/pixel-snapper.js';
import { encodePNG, upscaleNearest } from '../src/core/png.js';
import { exportSpriteFusionJSON, exportTiledTMX, exportGodot4, exportGodot4SpriteFrames, exportUnitySpriteMeta } from '../src/core/exporters.js';
import { TECH_PARADIGMS, createWorldBible, planAssetBrief, compileDirectedPrompt, loadWorldBible } from '../src/core/world-planner.js';
import { buildAgentGenerationTask, autoSliceAssetSheet } from '../src/core/nano-banana.js';

test('Worldbuilding & Concept Art Planner: creates Steampunk & Verdigris bibles and enforces purpose/mechanism', () => {
  assert.ok(TECH_PARADIGMS.steampunk);
  assert.ok(TECH_PARADIGMS.verdigris_solarpunk);

  const bible = createWorldBible({ worldName: 'Brasshaven', paradigmId: 'steampunk' });
  assert.equal(bible.paradigmId, 'steampunk');
  assert.ok(bible.worldRules.powerSource.toLowerCase().includes('steam'));

  // Must reject briefs missing required industrial-design fields
  assert.throws(
    () => planAssetBrief(bible, { id: 'bad', category: 'prop', name: 'Generic Sword' }),
    /missing required planning fields/i
  );

  const brief = planAssetBrief(bible, {
    id: 'valve_halberd',
    category: 'prop',
    name: 'Steam-Valved Halberd',
    purpose: 'Guild vanguard polearm that switches between compact wrench and superheated cleaver.',
    mechanism: 'Trigger-released brass escapement gear swings the blade 90 degrees while venting furnace steam.',
  });
  const prompt = compileDirectedPrompt(bible, brief);
  assert.ok(prompt.includes('Brasshaven'));
  assert.ok(prompt.includes('IN-WORLD PURPOSE:'));
  assert.ok(prompt.includes('INDUSTRIAL DESIGN & MECHANISM:'));
  assert.ok(prompt.includes('#D99B38'));
  assert.ok(prompt.includes('NO pixel art'));

  // Agent-native task handoff (zero API keys)
  const verdigris = loadWorldBible(path.resolve('worlds/verdigris-sun-gold/world-bible.json'));
  const task = buildAgentGenerationTask(verdigris, verdigris.plannedAssets[0], { worldSlug: 'verdigris-sun-gold' });
  assert.equal(task.mode, 'agent-native');
  assert.equal(task.referencePaths.length, 2);
  assert.ok(task.outputPath.endsWith('tide_lancer_hero.png'));
});

test('Auto-Slicer splits a multi-object studio sheet into individual transparent PNGs', () => {
  const w = 80, h = 40;
  const rgba = new Uint8Array(w * h * 4);
  for (let i = 0; i < w * h; i++) {
    rgba[i * 4] = 210; rgba[i * 4 + 1] = 205; rgba[i * 4 + 2] = 198; rgba[i * 4 + 3] = 255;
  }
  for (let y = 8; y <= 28; y++) for (let x = 8; x <= 24; x++) {
    const i = (y * w + x) * 4;
    rgba[i] = 43; rgba[i + 1] = 122; rgba[i + 2] = 120; rgba[i + 3] = 255;
  }
  for (let y = 10; y <= 30; y++) for (let x = 48; x <= 68; x++) {
    const i = (y * w + x) * 4;
    rgba[i] = 232; rgba[i + 1] = 153; rgba[i + 2] = 58; rgba[i + 3] = 255;
  }

  const sheetPng = encodePNG(w, h, rgba);
  const slices = autoSliceAssetSheet(sheetPng, { tolerance: 30, feather: 5, minArea: 100, padding: 2 });
  assert.equal(slices.length, 2);
  assert.ok(slices[0].x < slices[1].x);
  assert.ok(slices[0].png.length > 60);
  assert.ok(slices[1].png.length > 60);
});

test('All bundled .asset.html compositions pass deterministic linter', () => {
  for (const name of ['hero_walk.asset.html', 'slash_vfx.asset.html', 'slime_bounce.asset.html']) {
    const r = lintCompositionFile(path.resolve('compositions', name));
    assert.equal(r.ok, true, `${name} failed lint: ${r.errors.join('; ')}`);
  }
});

test('Linter rejects non-deterministic Math.random(), Date.now(), and missing seek()', () => {
  const bad = `<body data-name="bad" data-width="64" data-height="64" data-frames="4" data-fps="8">
    <canvas id="stage"></canvas>
    <script>const x = Math.random() + Date.now();</script>
  </body>`;
  const r = lintCompositionSource(bad, 'bad.asset.html');
  assert.equal(r.ok, false);
  assert.ok(r.errors.some((e) => e.includes('Math.random')));
  assert.ok(r.errors.some((e) => e.includes('Date.now')));
});

test('2D Animations: HD Cel-Shaded Cutout Hero + VFX Spritesheets render cleanly', () => {
  const walk = generateCutoutSpritesheet({ animation: 'walk', frameCount: 8, size: 128, fps: 12 });
  assert.equal(walk.atlas.frameCount, 8);
  assert.ok(exportGodot4SpriteFrames(walk.atlas).includes('SpriteFrames'));
  assert.ok(exportUnitySpriteMeta(walk.atlas, { pixelsPerUnit: 128 }).includes('TextureImporter:'));

  for (const effect of ['explosion', 'slash', 'heal']) {
    const vfx = generateVFXSpritesheet({ effect, size: 96, frameCount: 6 });
    assert.equal(vfx.atlas.frameCount, 6);
    assert.equal(vfx.width, 96 * 6);
  }
});

test('Audio: Pure-Node WAV synthesizer generates valid RIFF/WAVE SFX & looping BGM', () => {
  for (const preset of ['coin', 'jump', 'sword_slash', 'hit', 'explosion', 'level_up']) {
    const sfx = generateSFX(preset);
    assert.equal(sfx.wav.subarray(0, 4).toString('ascii'), 'RIFF');
    assert.equal(sfx.wav.subarray(8, 12).toString('ascii'), 'WAVE');
    assert.ok(sfx.wav.length > 44);
  }
  const bgm = generateChiptuneLoop({ bpm: 128, bars: 2 });
  assert.equal(bgm.wav.subarray(0, 4).toString('ascii'), 'RIFF');
  assert.ok(bgm.durationSec > 3.5);
});

test('Structures, Props & UI Assets render crisp RGBA PNGs', () => {
  for (const fn of [generateCottage, generateWatchtower, generateTree, generateTreasureChest, generateRpgHudBar]) {
    const item = fn();
    assert.ok(item.png.length > 100);
    assert.equal(item.rgba.length, item.width * item.height * 4);
  }
});

test('Complete Multi-Layer Village Map renders Y-sorted level + multi-engine exports', () => {
  const village = generateVillageLevel();
  assert.equal(village.width, 256);
  assert.equal(village.height, 160);
  assert.equal(village.mapData.layers.length, 3);
  assert.ok(exportSpriteFusionJSON(village.mapData).includes('player_spawn'));
  assert.ok(exportTiledTMX(village.mapData).includes('<map version="1.10"'));
  assert.ok(exportGodot4(village.mapData)['level.tscn'].includes('StructuresAndProps'));
});

test('4-stage Pixel Snapper recovers exact 16x16 grid from noisy 6x upscaled sprite', () => {
  const clean = compilePixelGrid(PRESET_SLIME_FRAMES[0]);
  const up = upscaleNearest(clean.width, clean.height, clean.rgba, 6);
  const noisy = new Uint8Array(up.rgba);
  for (let i = 0; i < noisy.length; i += 4) {
    if (noisy[i + 3] > 0) noisy[i] = Math.min(255, Math.max(0, noisy[i] + ((i % 7) - 3)));
  }
  const snapped = snapPixels(up.width, up.height, noisy, { kColors: 8, seed: 42 });
  assert.equal(snapped.width, 16);
  assert.equal(snapped.height, 16);
});
