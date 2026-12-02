# 03 — Prototype Log: Zoggers

> **Stage:** Prototype (Promoted to Build in Factory Monorepo)  
> **Lead Pillars:** Development & Tools, Game Design

## 1. Vertical Slice Summary
- **Playable Entry Scene:** `res://game.tscn` (`games/zoggers/game.gd`)
- **Core Loop:** Tap or drag horizontally to catch falling colored orbs; 3 misses end the run; instant tap-to-restart.
- **Next Opportunities (Build Stage):**
  - Adopt `shared/godot/core/` (`LabRunState`, `LabSfxSynth`, `LabTelemetryLog`) for persistent high score, audio feedback, and telemetry.
  - Add combo streaks, catch pop VFX, and color-match bonus mechanics.
