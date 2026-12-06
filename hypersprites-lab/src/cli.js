#!/usr/bin/env node
import fs from 'node:fs';
import path from 'node:path';
import http from 'node:http';
import { fileURLToPath } from 'node:url';
import { lintCompositionFile } from './core/linter.js';
import { decodePNG } from './core/png.js';
import { snapPixels } from './core/pixel-snapper.js';
import { generateWangTileset } from './core/autotile.js';
import { generateCutoutSpritesheet } from './core/cutout-rig.js';
import { videoToSpritesheet } from './core/hd-animation.js';
import { exportSpriteFusionJSON, exportTiledJSON, exportTiledTMX, exportGodot4, exportGodot4SpriteFrames, exportUnitySpriteMeta } from './core/exporters.js';
import { TECH_PARADIGMS, createWorldBible, planAssetBrief, compileDirectedPrompt, saveWorldBible, loadWorldBible } from './core/world-planner.js';
import { buildAgentGenerationTask, autoSliceAssetSheet } from './core/nano-banana.js';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const ROOT = path.resolve(__dirname, '..');
const WORLDS_DIR = path.join(ROOT, 'worlds');

function usage() {
  console.log(`
HyperSprites Lab — Agent-Native Concept Art, Worldbuilding & 2D Game Asset Pipeline
(100% Free & Local · Zero API Keys · Built for Antigravity & Gemini)

Usage:
  hypersprites preview [port=3456]
      Launch the live HyperSprites Lab (Worldbuilding Planner, Concept Art Briefs, Agent Handoff, Auto-Slicer & Studio).

  hypersprites world init <slug> [paradigm=verdigris_solarpunk]
      Create a new World Bible (paradigms: ${Object.keys(TECH_PARADIGMS).join(', ')}).

  hypersprites world prompt <slug> <assetId>
      Compile a locked, reference-chained directed prompt for a planned Concept Art Brief.

  hypersprites world task <slug> <assetId> [aspectRatio=1:1]
      Output the full Agent-Native generation task JSON (prompt + chained referencePaths + outputPath) for Antigravity/Gemini.

  hypersprites slice <sheet.png> <outDir> [tolerance=42]
      Strip studio background and auto-slice a multi-asset production sheet into individual transparent PNGs.

  hypersprites lint <file-or-dir>
      Validate deterministic composition contracts (metadata, seek(), zero Math.random/Date.now).

  hypersprites init <dir>
      Scaffold a new HyperSprites project with worlds/, compositions/, and skills/hypersprites/SKILL.md.

  hypersprites render cutout <idle|walk|run|jump|attack> <outDir> [size=128] [frames=8]
      Headless-render a 2D cutout spritesheet + Atlas JSON + Godot 4 .tres + Unity .meta.

  hypersprites wang <meadow|snow|dungeon> <outDir> [tileSize=16]
      Generate a seamless 16-tile Dual-Grid Wang tileset PNG + atlas JSON.

  hypersprites snap <input.png> <output.png> [kColors=16] [pixelSize=0]
      Snap a blurry AI PNG onto a crisp 1:1 pixel grid & quantized palette.

  hypersprites video-to-sheet <input.mp4> <outDir> [fps=12] [maxFrames=24]
      Extract frames via local FFmpeg, strip solid BG, bottom-center align, and pack atlas.
`);
}

function listCompositions(dir) {
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir)
    .filter((f) => f.endsWith('.asset.html'))
    .sort()
    .map((f) => {
      const full = path.join(dir, f);
      const report = lintCompositionFile(full);
      return { file: f, ...report };
    });
}

function listWorlds() {
  if (!fs.existsSync(WORLDS_DIR)) return [];
  return fs.readdirSync(WORLDS_DIR)
    .filter((d) => fs.existsSync(path.join(WORLDS_DIR, d, 'world-bible.json')))
    .sort()
    .map((slug) => {
      const bible = loadWorldBible(path.join(WORLDS_DIR, slug, 'world-bible.json'));
      return { slug, worldName: bible.worldName, paradigmId: bible.paradigmId, paradigmName: bible.paradigmName, assetCount: bible.plannedAssets.length };
    });
}

function listGeneratedAssets(slug) {
  const dir = path.join(WORLDS_DIR, slug, 'generated');
  if (!fs.existsSync(dir)) return [];
  return fs.readdirSync(dir)
    .filter((f) => /\.(png|jpg|jpeg|webp)$/i.test(f))
    .sort()
    .map((f) => `worlds/${slug}/generated/${f}`);
}

function safeSlug(raw) {
  return String(raw || 'custom-world').toLowerCase().replace(/[^a-z0-9-_]+/g, '-').replace(/^-|-$/g, '') || 'custom-world';
}

function startPreviewServer(port = 3456, host = '127.0.0.1') {
  const compDir = path.join(ROOT, 'compositions');
  const studioHtmlPath = path.join(ROOT, 'public', 'studio.html');

  const readBody = (req) => new Promise((res, rej) => {
    const c = []; req.on('data', (d) => c.push(d)); req.on('end', () => res(Buffer.concat(c))); req.on('error', rej);
  });
  const sendJson = (res, code, data) => {
    res.writeHead(code, { 'content-type': 'application/json; charset=utf-8' });
    res.end(JSON.stringify(data));
  };

  const server = http.createServer(async (req, res) => {
    const url = new URL(req.url, `http://${host}:${port}`);
    try {
      if (req.method === 'GET' && (url.pathname === '/' || url.pathname === '/index.html')) {
        res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
        return res.end(fs.readFileSync(studioHtmlPath, 'utf8'));
      }

      // --- WORLDBUILDING & CONCEPT ART LAB API (ZERO API KEYS) ---
      if (req.method === 'GET' && url.pathname === '/api/paradigms') {
        return sendJson(res, 200, { paradigms: Object.values(TECH_PARADIGMS) });
      }
      if (req.method === 'GET' && url.pathname === '/api/worlds') {
        return sendJson(res, 200, { worlds: listWorlds() });
      }
      if (req.method === 'GET' && url.pathname === '/api/world/bible') {
        const slug = safeSlug(url.searchParams.get('world') || 'verdigris-sun-gold');
        const biblePath = path.join(WORLDS_DIR, slug, 'world-bible.json');
        if (!fs.existsSync(biblePath)) return sendJson(res, 404, { error: `World "${slug}" not found` });
        return sendJson(res, 200, { slug, bible: loadWorldBible(biblePath), generatedAssets: listGeneratedAssets(slug) });
      }
      if (req.method === 'POST' && url.pathname === '/api/world/bible') {
        const body = JSON.parse((await readBody(req)).toString('utf8'));
        const slug = safeSlug(body.slug || body.worldName);
        const biblePath = path.join(WORLDS_DIR, slug, 'world-bible.json');
        const existing = fs.existsSync(biblePath) ? loadWorldBible(biblePath) : null;
        const bible = createWorldBible({
          worldName: body.worldName || existing?.worldName || slug,
          paradigmId: body.paradigmId || existing?.paradigmId || 'verdigris_solarpunk',
          cultureSummary: body.cultureSummary || existing?.worldRules?.cultureSummary,
          architectureNotes: body.architectureNotes || existing?.worldRules?.architectureNotes,
          referenceImages: existing?.referenceChain || [],
        });
        if (existing?.plannedAssets?.length) bible.plannedAssets = existing.plannedAssets;
        saveWorldBible(bible, biblePath);
        return sendJson(res, 200, { slug, bible });
      }
      if (req.method === 'POST' && url.pathname === '/api/world/plan') {
        const body = JSON.parse((await readBody(req)).toString('utf8'));
        const slug = safeSlug(body.slug);
        const biblePath = path.join(WORLDS_DIR, slug, 'world-bible.json');
        if (!fs.existsSync(biblePath)) return sendJson(res, 404, { error: `World "${slug}" not found` });
        const bible = loadWorldBible(biblePath);
        const entry = planAssetBrief(bible, body.brief || {});
        saveWorldBible(bible, biblePath);
        const task = buildAgentGenerationTask(bible, entry, { worldSlug: slug, aspectRatio: body.aspectRatio });
        return sendJson(res, 200, { slug, entry, compiledPrompt: task.prompt, task, bible });
      }
      if (req.method === 'POST' && url.pathname === '/api/world/agent-task') {
        const body = JSON.parse((await readBody(req)).toString('utf8'));
        const slug = safeSlug(body.slug);
        const biblePath = path.join(WORLDS_DIR, slug, 'world-bible.json');
        if (!fs.existsSync(biblePath)) return sendJson(res, 404, { error: `World "${slug}" not found` });
        const bible = loadWorldBible(biblePath);
        const brief = body.brief || bible.plannedAssets.find((a) => a.id === body.assetId);
        if (!brief) return sendJson(res, 404, { error: 'Asset brief not found' });
        const task = buildAgentGenerationTask(bible, brief, { worldSlug: slug, aspectRatio: body.aspectRatio });
        if (body.savePending) {
          fs.writeFileSync(path.join(WORLDS_DIR, slug, 'pending-task.json'), JSON.stringify(task, null, 2));
        }
        return sendJson(res, 200, { task });
      }
      if (req.method === 'POST' && url.pathname === '/api/slice') {
        const body = JSON.parse((await readBody(req)).toString('utf8'));
        const slices = autoSliceAssetSheet(Buffer.from(body.png_base64, 'base64'), {
          tolerance: Number(body.tolerance) || 42,
          minArea: Number(body.minArea) || 100,
        });
        return sendJson(res, 200, {
          count: slices.length,
          slices: slices.map((s) => ({
            index: s.index,
            width: s.width,
            height: s.height,
            x: s.x,
            y: s.y,
            png_base64: s.png.toString('base64'),
          })),
        });
      }
      const worldImgMatch = url.pathname.match(/^\/worlds\/([a-z0-9-_]+)\/(references|generated)\/([a-zA-Z0-9._-]+)$/);
      if (req.method === 'GET' && worldImgMatch) {
        const target = path.join(WORLDS_DIR, worldImgMatch[1], worldImgMatch[2], worldImgMatch[3]);
        if (!fs.existsSync(target)) return sendJson(res, 404, { error: 'World image not found' });
        const ext = path.extname(target).toLowerCase();
        const mime = ext === '.jpg' || ext === '.jpeg' ? 'image/jpeg' : ext === '.webp' ? 'image/webp' : 'image/png';
        res.writeHead(200, { 'content-type': mime });
        return res.end(fs.readFileSync(target));
      }

      // --- COMPOSITIONS, TILEMAP & PIXEL SNAPPER API ---
      if (req.method === 'GET' && url.pathname === '/api/compositions') {
        return sendJson(res, 200, { compositions: listCompositions(compDir) });
      }
      const compMatch = url.pathname.match(/^\/compositions\/([a-zA-Z0-9._-]+\.asset\.html)$/);
      if (req.method === 'GET' && compMatch) {
        const target = path.join(compDir, compMatch[1]);
        if (!fs.existsSync(target)) return sendJson(res, 404, { error: 'Not found' });
        res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
        return res.end(fs.readFileSync(target, 'utf8'));
      }
      if (req.method === 'POST' && url.pathname === '/api/export-atlas') {
        const body = JSON.parse((await readBody(req)).toString('utf8'));
        return sendJson(res, 200, {
          godot_tres: exportGodot4SpriteFrames(body.atlas),
          unity_meta: exportUnitySpriteMeta(body.atlas, { pixelsPerUnit: body.atlas.frameWidth }),
        });
      }
      if (req.method === 'POST' && url.pathname === '/api/wang') {
        const body = JSON.parse((await readBody(req)).toString('utf8'));
        const wang = generateWangTileset({ biome: body.biome || 'meadow', tileSize: Number(body.tileSize) || 16 });
        return sendJson(res, 200, { png_base64: wang.sheet.png.toString('base64'), atlas: wang.sheet.atlas });
      }
      if (req.method === 'POST' && url.pathname === '/api/export-map') {
        const body = JSON.parse((await readBody(req)).toString('utf8'));
        if (body.format === 'json') return sendJson(res, 200, { content: exportSpriteFusionJSON(body.map) });
        if (body.format === 'tiled_json') return sendJson(res, 200, { content: exportTiledJSON(body.map) });
        if (body.format === 'tmx') return sendJson(res, 200, { content: exportTiledTMX(body.map) });
        if (body.format === 'godot4') return sendJson(res, 200, { files: exportGodot4(body.map) });
        return sendJson(res, 400, { error: 'Unknown format' });
      }
      if (req.method === 'POST' && url.pathname === '/api/snap') {
        const body = JSON.parse((await readBody(req)).toString('utf8'));
        const dec = decodePNG(Buffer.from(body.png_base64, 'base64'));
        const snapped = snapPixels(dec.width, dec.height, dec.rgba, {
          kColors: Number(body.k_colors) || 16,
          pixelSize: Number(body.pixel_size) || 0,
        });
        return sendJson(res, 200, {
          width: snapped.width,
          height: snapped.height,
          detectedStepX: snapped.detectedStepX,
          detectedStepY: snapped.detectedStepY,
          png_base64: snapped.png.toString('base64'),
        });
      }
      sendJson(res, 404, { error: 'Not found' });
    } catch (err) {
      sendJson(res, 500, { error: err.message });
    }
  });

  server.listen(port, host, () => {
    console.log(`HyperSprites Lab running at http://${host}:${port}`);
    console.log('100% Free, Local & Agent-Native (Zero API Keys) — Built for Antigravity & Gemini.');
  });
  return server;
}

if (process.argv[1] && path.resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const [, , cmd, ...args] = process.argv;
  if (!cmd || cmd === '--help' || cmd === '-h') {
    usage();
  } else if (cmd === 'preview') {
    startPreviewServer(Number(args[0]) || 3456);
  } else if (cmd === 'world' && args[0] === 'init') {
    const slug = safeSlug(args[1] || 'my-world');
    const paradigmId = args[2] || 'verdigris_solarpunk';
    const bible = createWorldBible({ worldName: args[1] || slug, paradigmId });
    const outPath = path.join(WORLDS_DIR, slug, 'world-bible.json');
    saveWorldBible(bible, outPath);
    fs.mkdirSync(path.join(WORLDS_DIR, slug, 'references'), { recursive: true });
    fs.mkdirSync(path.join(WORLDS_DIR, slug, 'generated'), { recursive: true });
    console.log(`Created World Bible (${paradigmId}) at ${outPath}`);
  } else if (cmd === 'world' && args[0] === 'prompt') {
    const [slug, assetId] = [safeSlug(args[1]), args[2]];
    const bible = loadWorldBible(path.join(WORLDS_DIR, slug, 'world-bible.json'));
    const brief = bible.plannedAssets.find((a) => a.id === assetId);
    if (!brief) { console.error(`Asset "${assetId}" not found in world "${slug}"`); process.exit(1); }
    console.log(compileDirectedPrompt(bible, brief));
  } else if (cmd === 'world' && args[0] === 'task') {
    const [slug, assetId, aspectRatio] = [safeSlug(args[1]), args[2], args[3]];
    const bible = loadWorldBible(path.join(WORLDS_DIR, slug, 'world-bible.json'));
    const brief = bible.plannedAssets.find((a) => a.id === assetId);
    if (!brief) { console.error(`Asset "${assetId}" not found in world "${slug}"`); process.exit(1); }
    console.log(JSON.stringify(buildAgentGenerationTask(bible, brief, { worldSlug: slug, aspectRatio }), null, 2));
  } else if (cmd === 'slice') {
    const [inp, outDir = './sliced', tol = '42'] = args;
    fs.mkdirSync(outDir, { recursive: true });
    const slices = autoSliceAssetSheet(fs.readFileSync(inp), { tolerance: Number(tol) });
    for (const s of slices) {
      fs.writeFileSync(path.join(outDir, `asset_${String(s.index).padStart(2, '0')}.png`), s.png);
    }
    console.log(`Auto-sliced ${slices.length} transparent PNG assets into ${outDir}`);
  } else if (cmd === 'lint') {
    const target = path.resolve(args[0] || 'compositions');
    const files = fs.statSync(target).isDirectory()
      ? fs.readdirSync(target).filter((f) => f.endsWith('.asset.html')).map((f) => path.join(target, f))
      : [target];
    let failed = 0;
    for (const f of files) {
      const r = lintCompositionFile(f);
      if (r.ok) {
        console.log(`PASS  ${path.basename(f)} (${r.meta.width}x${r.meta.height}, ${r.meta.frames} frames @ ${r.meta.fps}fps)`);
      } else {
        failed++;
        console.error(`FAIL  ${path.basename(f)}:`);
        for (const e of r.errors) console.error(`  - ${e}`);
      }
    }
    if (failed > 0) process.exit(1);
  } else if (cmd === 'init') {
    const dest = path.resolve(args[0] || 'my-game-assets');
    fs.mkdirSync(path.join(dest, 'compositions'), { recursive: true });
    fs.mkdirSync(path.join(dest, 'skills/hypersprites'), { recursive: true });
    fs.copyFileSync(path.join(ROOT, 'skills/hypersprites/SKILL.md'), path.join(dest, 'skills/hypersprites/SKILL.md'));
    for (const f of fs.readdirSync(path.join(ROOT, 'compositions'))) {
      fs.copyFileSync(path.join(ROOT, 'compositions', f), path.join(dest, 'compositions', f));
    }
    console.log(`Initialized HyperSprites Lab project in ${dest}`);
  } else if (cmd === 'render' && args[0] === 'cutout') {
    const [, animation = 'walk', outDir = './out', size = '128', frames = '8'] = args;
    fs.mkdirSync(outDir, { recursive: true });
    const sheet = generateCutoutSpritesheet({ animation, size: Number(size), frameCount: Number(frames) });
    fs.writeFileSync(path.join(outDir, `hero_${animation}.png`), sheet.png);
    fs.writeFileSync(path.join(outDir, `hero_${animation}.json`), JSON.stringify(sheet.atlas, null, 2));
    fs.writeFileSync(path.join(outDir, `hero_${animation}.tres`), exportGodot4SpriteFrames(sheet.atlas));
    fs.writeFileSync(path.join(outDir, `hero_${animation}.png.meta`), exportUnitySpriteMeta(sheet.atlas, { pixelsPerUnit: Number(size) }));
    console.log(`Rendered HD 2D ${animation} spritesheet + Godot/Unity exports to ${outDir}`);
  } else if (cmd === 'wang') {
    const [biome = 'meadow', outDir = './out', ts = '16'] = args;
    fs.mkdirSync(outDir, { recursive: true });
    const wang = generateWangTileset({ biome, tileSize: Number(ts) });
    fs.writeFileSync(path.join(outDir, `${biome}_wang.png`), wang.sheet.png);
    fs.writeFileSync(path.join(outDir, `${biome}_wang.json`), JSON.stringify(wang.sheet.atlas, null, 2));
    console.log(`Generated 16-tile ${biome} Wang tileset in ${outDir}`);
  } else if (cmd === 'snap') {
    const [inp, out, k = '16', px = '0'] = args;
    const dec = decodePNG(fs.readFileSync(inp));
    const res = snapPixels(dec.width, dec.height, dec.rgba, { kColors: Number(k), pixelSize: Number(px) });
    fs.writeFileSync(out, res.png);
    console.log(`Snapped ${dec.width}x${dec.height} -> ${res.width}x${res.height} -> ${out}`);
  } else if (cmd === 'video-to-sheet') {
    const [vid, outDir = './out', fps = '12', maxFrames = '24'] = args;
    fs.mkdirSync(outDir, { recursive: true });
    const sheet = videoToSpritesheet(vid, { fps: Number(fps), maxFrames: Number(maxFrames) });
    fs.writeFileSync(path.join(outDir, 'spritesheet.png'), sheet.png);
    fs.writeFileSync(path.join(outDir, 'atlas.json'), JSON.stringify(sheet.atlas, null, 2));
    console.log(`Packed ${sheet.atlas.frameCount} video frames to ${outDir}`);
  } else {
    usage();
    process.exit(1);
  }
}

export { startPreviewServer, listCompositions, listWorlds };
