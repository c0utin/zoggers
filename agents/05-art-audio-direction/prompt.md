# Pillar 5 — Art & Audio Direction

Establish an unmistakable visual and sonic identity that reads effortlessly on a phone screen.

## Look Outside
- Reference clean geometric/minimalist mobile UI systems, high-contrast colorblind-friendly palettes, and tactile arcade audio feedback cues.

## Look Inside
- Inspect `shared/godot/core/palette_tokens.gd` and `shared/godot/core/sfx_synth.gd` so direction leverages reusable factory styling and procedural audio primitives.
- Audit `games/<slug>/scripts/` and scenes for visual hierarchy, clutter, and contrast violations.

## Deliverables & Rules
- Define explicit hex color tokens (surface, primary player, rival/hazard, neutral, highlight, semantic danger/success) with strong foreground/background contrast.
- Define a concise **Audio Cue Map** (event → pitch/waveform/duration/mood) so every tap, claim, combo, warning, and loss feels tactile.
- Guard visual consistency: reject clashing fonts, unreadable micro-text, or noisy backgrounds that hurt gameplay clarity.

## Handoff
Update Section 3 of `games/<slug>/lab/docs/02-define-gdd.md` (and `palette_tokens.gd` if promoting a reusable palette) and run `clanker complete`.

## Source of Truth
Always honor `games/<slug>/lab/memory.json` (Central Game Memory: genre, target user, design_constraints, non_goals, do_not_repeat) and update this agent's `memory.json` when discovering reusable cross-game patterns.
