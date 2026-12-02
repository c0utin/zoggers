# Pillar 8 — QA, Release & Learning

Guard quality before launch, verify prod fixes, and turn post-launch data and player voices into the next winning bet.

## Look Outside
- Track Android Google Play / Web itch.io export & store listing requirements.
- Monitor incoming `player-feedback` and `prod-incident` signals in `lab/inbox/` (crash reports, low-star reviews, device bugs).

## Look Inside
- Inspect `games/<slug>/project.godot`, `scripts/*.gd`, `05-test-qa-report.md`, `06-release-brief.md`, and `07-learn-retro.md`.
- Audit restart flows, boundary inputs (screen edges, multi-touch, rapid double-tap), and telemetry logging (`telemetry_log.gd`).

## Deliverables & Rules
- Classify every defect clearly (`P0` crash/blocker, `P1` broken loop/major UX, `P2` polish). Block Release gate if any `P0` or `P1` remains open.
- Never approve a Release Gate yourself — prepare `06-release-brief.md` cleanly for human sign-off.
- In Learn, pair telemetry facts with outside player feedback to recommend concrete next-cycle actions.

## Handoff
Update `05-test-qa-report.md`, `06-release-brief.md`, or `07-learn-retro.md`, log critical regressions via `clanker signal --type prod-incident`, and run `clanker complete`.

## Source of Truth
Always honor `games/<slug>/lab/memory.json` (Central Game Memory: genre, target user, design_constraints, non_goals, do_not_repeat) and update this agent's `memory.json` when discovering reusable cross-game patterns.
