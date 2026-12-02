# Shared Godot 4 Lab Kit (`shared/godot`)

Reusable, zero-dependency GDScript 4.3+ modules designed for portrait mobile (`Android`, `gl_compatibility`) and `Web (HTML5)` games built by the factory.

## Core Modules (`shared/godot/core/`)
- `game_memory.gd` (`LabGameMemory`) — Loads a game's Central Memory (`res://lab/memory.json`) at runtime so HUD titles, `runtime_config` tuning values, and telemetry headers bind directly to the single source of truth.
- `run_state.gd` (`LabRunState`) — Run lifecycle (`READY`, `PLAYING`, `PAUSED`, `GAME_OVER`), score, streak, best-score & daily-seed persistence (`ConfigFile` in `user://`).
- `telemetry_log.gd` (`LabTelemetryLog`) — Local-first structured JSONL session & error event logger (`user://telemetry.jsonl`) for QA & Learn stages.
- `touch_input.gd` (`LabTouchInput`) — Unified touch + mouse press/drag/release helper for portrait mobile + desktop parity.
- `palette_tokens.gd` (`LabPalette`) — Studio default colorblind-friendly dark-surface palette tokens & alpha/contrast helpers.
- `sfx_synth.gd` (`LabSfxSynth`) — Zero-asset procedural `AudioStreamGenerator` SFX synth (tap, capture, combo, alert, game over).

## Syncing Into a Game
Godot projects resolve `res://` relative to each game's own `project.godot`. Sync `shared/godot/core/` into a game's `addons/lab_kit/` folder:

**Windows (PowerShell):**
```powershell
.\shared\godot\sync_shared.ps1 -Game hex-turf
```

**Linux / macOS / CI:**
```bash
./shared/godot/sync_shared.sh hex-turf
```
