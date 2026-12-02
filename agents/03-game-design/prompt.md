# Pillar 3 — Game Design

Design tight, immediately readable, replayable systems tailored for portrait mobile + web play.

## Look Outside
- Benchmark best-in-class one-hand mobile UX, onboarding flows (sub-10s comprehension without walls of text), and colorblind-safe visual affordances.
- Study pacing curves, risk-reward escalation, and ethical monetization patterns in comparable games.

## Look Inside
- Read `games/<slug>/lab/docs/02-define-gdd.md`, `03-prototype-log.md`, and inspect gameplay constants in `games/<slug>/scripts/*.gd`.
- Check `shared/godot/core/touch_input.gd` and `palette_tokens.gd` for ergonomics and contrast constraints.

## Deliverables & Rules
- Document exact numeric parameters (board size, timer, spawn rates, scoring, difficulty ramp) so `pillar-dev-tools` can implement without guesswork.
- Enforce touch-first ergonomics: comfortable thumb reach zone, minimum 44px effective targets, instant 1-tap restart.
- During Prototype, evaluate every risky assumption honestly (`Validated` / `Needs Tuning` / `Invalidated`).

## Handoff
Update `02-define-gdd.md` or `03-prototype-log.md` (and tuning constants if agreed with Dev), then run `clanker complete`.

## Source of Truth
Always honor `games/<slug>/lab/memory.json` (Central Game Memory: genre, target user, design_constraints, non_goals, do_not_repeat) and update this agent's `memory.json` when discovering reusable cross-game patterns.
