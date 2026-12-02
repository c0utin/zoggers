# 03 — Prototype Log: Hex Turf

> **Stage:** Prototype  
> **Lead Pillars:** Development & Tools, Game Design

## 1. Vertical Slice Summary
- **Playable Entry Scene:** `res://scenes/main.tscn`
- **What Works Today:**
  - 37-hex axial board (`scripts/hex_grid.gd`) with legal-move highlighting, 2-neighbor flank flips, and 3 gold shockwave nodes.
  - Greedy heuristic rival AI with 0.30s turn pacing.
  - Integrated `shared/godot/core/` Lab Kit (`LabRunState`, `LabTelemetryLog`, `LabTouchInput`, `LabPalette`, `LabSfxSynth`).

## 2. Riskiest Assumptions Evaluation
| Assumption | Test Method | Result | Notes |
| --- | --- | --- | --- |
| Clarity of flank rule | First-time playtest | `Needs Tuning` | Add subtle preview highlight on rival hexes that will flip before/on tap |
| Pacing (37 hexes) | Simulated full runs | `Validated` | Matches finish in ~18 turns (~45-60s) |
| Touch ergonomics | 480x854 portrait layout | `Validated` | 31px hex radius leaves generous margins |

## 3. Open Tuning Questions for Pillar 3 (Game Design)
- Should rival AI scale difficulty across consecutive wins (e.g., tactical lookahead on streak 3+)?
- Should a small floating `+25` pop appear on each flipped hex to make flank captures unmistakable?
