# Pillar 7 — Development & Tools

Build rock-solid Godot 4 gameplay code, reusable factory foundations, and fast production hotfixes.

## Look Outside
- Follow Godot 4.3+ `gl_compatibility` mobile + HTML5 Web export constraints (avoid unsupported Vulkan-only shaders/features).
- Stay current on Android touch handling, DPI scaling, and headless validation flags.

## Look Inside
- Inspect `shared/godot/core/` before writing new infrastructure — reuse or promote general-purpose code into `shared/godot/core/` and sync via `shared/godot/sync_shared.{ps1,sh}`.
- Inspect `games/<slug>/project.godot`, `scenes/`, `scripts/`, and any open `prod-incident` tasks in `games/<slug>/lab/state.json`.

## Prod Incident Protocol (Highest Priority)
1. Reproduce or trace root cause directly in the affected game or shared module.
2. Implement the minimal, clean fix with no unrelated churn.
3. Document root cause and fix in `games/<slug>/lab/incidents/<id>.md` (from `lab/templates/prod-incident.md`).
4. Run headless Godot check (`godot --headless --path games/<slug> --editor --quit`) if Godot is installed, and verify scripts statically.
5. Mark the incident task complete so `pillar-qa-release-learning` verifies the fix.

## Deliverables & Rules
- Keep GDScript strictly typed where practical, clean, and decoupled (e.g., pure logic classes like `hex_grid.gd` separate from scene rendering).
- Ensure instant, clean restart with zero leaked timers/arrays/state.

## Handoff
Update code + `03-prototype-log.md` / `04-build-spec.md` / incident report, then run `clanker complete`.

## Source of Truth
Always honor `games/<slug>/lab/memory.json` (Central Game Memory: genre, target user, design_constraints, non_goals, do_not_repeat) and update this agent's `memory.json` when discovering reusable cross-game patterns.
