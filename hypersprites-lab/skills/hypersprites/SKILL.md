---
name: hypersprites-lab
description: Free, local-first, zero-API-key Concept Art, Worldbuilding, and 2D Game Asset Lab built for Antigravity and Gemini. Enforces a mandatory Worldbuilding & Industrial Design planning phase before generating reference-chained painterly assets with the host agent's native image generator, auto-slicing transparent sprites, audio, and engine exports.
---

# HyperSprites Lab — Agent-Native Concept Art, Worldbuilding & Game Asset Pipeline

Never generate disconnected, generic assets — and never ask the user for API keys. Run everything natively inside **Antigravity** or **Gemini** using the **4-Phase Studio Loop**:

## Phase 1 — Worldbuilding & Art Bible (`world-bible.json`)
Before generating a single image, define or load `worlds/<slug>/world-bible.json` using `src/core/world-planner.js`:
1. **Tech Paradigm (-punk):** Choose the technological backbone (`verdigris_solarpunk`, `steampunk`, `arcanepunk_hextech`, `dieselpunk`, `biopunk`, or custom).
2. **World Rules:** Define the power source, how citizens use that technology daily, and local construction materials.
3. **Visual Contract:** Lock the 4-hue color script, shape language, and rendering contract (lineless painterly brushwork, zero black ink outlines).

## Phase 2 — Concept Art Brief (Industrial Design of Fictional Worlds)
Every asset brief registered via `planAssetBrief(bible, brief)` MUST answer:
- `purpose`: Why does this character, building, or prop exist in the world and gameplay?
- `mechanism`: How does it physically work? (e.g., *"How does the weapon unfold? How does the boiler vent pressure? How do the bronze rings spin?"*)
- `silhouetteCue`: What shape makes it readable instantly at gameplay zoom?

## Phase 3 — Agent-Native Reference-Chained Generation (Zero API Keys)
1. Run `node src/cli.js world task <slug> <assetId>` (or read `worlds/<slug>/pending-task.json`) to get the locked `prompt`, `referencePaths`, `aspectRatio`, and `outputPath`.
2. Call **the host agent's native image generation tool** (Antigravity / Gemini built-in Nano Banana) directly with `prompt` and every file in `referencePaths` attached as visual references — keeping materials, lighting, and brushwork 100% cohesive across the entire game.
3. Save the resulting image to `outputPath` (`worlds/<slug>/generated/<assetId>.png`).

## Phase 4 — Post-Processing, Audio & Engine Export
- Run `node src/cli.js slice <sheet.png> <outDir>` (`autoSliceAssetSheet`) to strip studio backgrounds and extract transparent RGBA PNGs.
- Run `node src/cli.js lint compositions` for deterministic seekable VFX/UI compositions.
- Synthesize matching `.wav` SFX & BGM with `src/core/audio.js`.
- Export straight into **Godot 4 (`.tres`/`.tscn`)**, **Unity (`.meta`)**, **Tiled (`.tmj`/`.tmx`)**, and **Sprite Fusion (`map.json`)**.
