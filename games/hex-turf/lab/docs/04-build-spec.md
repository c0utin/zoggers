# 04 — Build Spec & Production Ledger: Hex Turf

> **Stage:** Build  
> **Lead Pillars:** Development & Tools, Art & Content Production  
> **Support Pillars:** Art & Audio Direction, Production & Operations

## 1. Production Milestones
- [x] Live Flank Preview (`+N`) & multi-wave Chain-Reaction Cascades (`scripts/hex_grid.gd`, `scripts/main.gd`)
- [x] Tactical Terrain (4 symmetric Wall layouts, Fortified Bastions, Gold Shockwave Nodes)
- [x] RUN Mode: 4 escalating Rival AI personalities (up to 2-ply lookahead) + between-stage Perk Draft (`OVERCHARGE`, `SIEGE BREAKERS`, `TACTICAL SURGE`, `CHAIN BOUNTY`)
- [x] DAILY Mode: Deterministic UTC `YYYY-MM-DD` seeded board & best-score persistence (`LabRunState.today_seed()`)
- [x] Tactile Juice: floating popups, cascade flash waves, micro screen-shake, pentatonic `LabSfxSynth.play_cascade()`
- [ ] Shareable Emoji Daily Turf Result Card (`feat-shareable-daily-card` PDCA loop)

## 2. Asset & License Ledger
| Asset / Module | Source | License | Notes |
| --- | --- | --- | --- |
| Procedural GDScript hex visuals & UI | Original (Zoggers Game Lab) | Repo License | Zero external image assets |
| Procedural `LabSfxSynth` audio | Original (`shared/godot/core/sfx_synth.gd`) | Repo License | Zero external audio files |
| `addons/lab_kit/` modules | Synced from `shared/godot/core/` | Repo License | Keep in sync via `sync_shared.{ps1,sh}` |

## 3. Technical Verification
- **Headless Godot Command:** `godot --headless --path games/hex-turf --editor --quit`
- **Static & Rule Verifier:** `powershell -NoProfile -ExecutionPolicy Bypass -File .\games\hex-turf\tests\verify_hex_turf.ps1`
