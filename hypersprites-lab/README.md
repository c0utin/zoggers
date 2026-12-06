# HyperSprites Lab — Agent-Native Concept Art, Worldbuilding & 2D Game Asset Pipeline

**100% Free, Local & Zero API Keys** · Built to run directly inside **Antigravity** or **Gemini** · Zero paid MCP servers · Zero npm runtime dependencies (Node 18+).

HyperSprites Lab pairs a **Concept Art & Worldbuilding Planning Phase** (industrial design of fictional worlds + `-punk` technology paradigms + locked color scripts) with **Agent-Native reference-chained generation** (using Antigravity / Gemini's built-in image generator directly), a **connected-component transparent Auto-Slicer**, a **pure-Node WAV SFX/BGM synthesizer**, and a **HyperFrames-style deterministic composition Studio**.

## The 4-Phase Directed Art Loop

1. **Worldbuilding (`world-bible.json`)** — Pick a technology paradigm (`verdigris_solarpunk`, `steampunk`, `arcanepunk_hextech`, `dieselpunk`, `biopunk`), lock the world's **Power Source**, **Daily Tech Use**, **Materials**, **Shape Language**, and **4-Hue Color Script**, and anchor master visual reference images.
2. **Concept Art Industrial Design Brief** — Before generating any asset, define its **In-World Purpose** (*why does it exist in the world & gameplay?*) and **Functional Mechanism** (*how does it open, vent, fold, or harness the world's power source?*). Missing either field is rejected by the planner.
3. **Agent-Native Generation Handoff (Zero API Keys)** — `buildAgentGenerationTask()` compiles the World Bible + Concept Art Brief + chained `referencePaths` into a clean task spec (`pending-task.json` or CLI JSON) that Antigravity or Gemini executes directly using its built-in image generation tool.
4. **Auto-Slice, Audio & Engine Export** — Strip solid studio backgrounds, auto-slice multi-asset sheets into individual transparent RGBA PNGs, synthesize WAV SFX/BGM, and export ready-to-import atlases for **Godot 4 (`.tres`)**, **Unity (`.meta`)**, **Tiled (`.tmx`)**, and **Sprite Fusion JSON**.

## Quick Start

```bash
# 1. Launch the local HyperSprites Lab UI (Worldbuilding Planner + Studio)
npm run preview
# Open http://127.0.0.1:3456

# 2. Create a new Steampunk world from the CLI
node src/cli.js world init ironhaven steampunk

# 3. Output an Agent-Native generation task (prompt + referencePaths + outputPath)
node src/cli.js world task verdigris-sun-gold tide_lancer_hero 1:1

# 4. Auto-slice a multi-asset production sheet into individual transparent PNGs
node src/cli.js slice ./production_sheet.png ./sliced_assets

# 5. Run linter & full automated test suite
npm run lint && npm test
```

## Included Starter Worlds
- `worlds/verdigris-sun-gold/` — **Aurelia Tide-Citadel** (Tidal Solarpunk), pre-loaded with chained master arena & production-sheet references and 3 industrial-design asset briefs.
- `worlds/steampunk-clockwork/` — **Ironhaven Foundry Ward** (High-Pressure Steampunk), pre-loaded with Boiler-Knight Artificer, Pneumatic Dispatch Tower, and Steam-Valved Folding Halberd briefs.
