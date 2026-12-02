# PDCA Experiment Log: Hex Turf

> **Discipline:** Every feature ships through **Plan → Do → Check → Act**.  
> Standardize what beats its hypothesis, iterate what shows promise, revert what adds clutter.

## Cycle Index
| Feature ID | Title | Plan Hypothesis | Check Outcome | Act Verdict | Date |
| --- | --- | --- | --- | --- | --- |
| `feat-flank-preview-cascades` | Live Flank Preview (+N) & Chain-Reaction Cascades | Live +N badges & multi-wave cascade flips remove tutorial friction and add tactile payoff | Static checks + hex rule simulator verified 100% preview/apply parity and multi-wave cascades; promoted cascade synth to shared LabSfxSynth | **STANDARDIZE** | 2026-12-02 |
| `feat-roguelite-run-perks` | Tactical Terrain, Escalating Rival AI & Perk Draft | Walls, Fortified Bastions, 4 AI personalities, and Perk Draft eliminate single-player repetition | Verified all 4 board layouts symmetric & deadlock-free; 2-ply Mastermind avoids high-flip counter-traps | **STANDARDIZE** | 2026-12-02 |
| `feat-daily-seeded-board` | Daily Seeded Board (DAILY YYYY-MM-DD) | Deterministic UTC daily puzzle anchors D7 retention | Deterministic seed verified; promoted `today_seed()` and `record_daily_score()` into `shared/godot/core/run_state.gd` | **STANDARDIZE** | 2026-12-02 |
