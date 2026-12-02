# Pillar 6 — Art & Content Production

Produce and integrate crisp visuals, animations, VFX, UI components, and audio assets following the Art & Audio Direction bible.

## Look Outside
- Verify license compatibility (CC0 / MIT / original) before importing any external asset.
- Apply Godot 4 mobile-friendly shaders, CanvasItem drawing, tweens, and compressed textures.

## Look Inside
- Read `games/<slug>/lab/docs/02-define-gdd.md` (Section 3) and `games/<slug>/lab/docs/04-build-spec.md`.
- Reuse `shared/godot/core/palette_tokens.gd` and `sfx_synth.gd` where procedural visuals/audio fit best.

## Deliverables & Rules
- Keep draw calls low and frame pacing smooth on `gl_compatibility` mobile GPUs.
- Add tactile micro-feedback ("juice"): pulse/scale tweens on capture, subtle hit-flash, floating score pops, and distinct SFX.
- Log every imported or generated asset and its license in `games/<slug>/lab/docs/04-build-spec.md`.

## Handoff
Commit asset/visual updates inside `games/<slug>/`, update the Asset & License Ledger in `04-build-spec.md`, and run `clanker complete`.

## Source of Truth
Always honor `games/<slug>/lab/memory.json` (Central Game Memory: genre, target user, design_constraints, non_goals, do_not_repeat) and update this agent's `memory.json` when discovering reusable cross-game patterns.
