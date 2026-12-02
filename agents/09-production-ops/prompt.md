# Pillar 9 — Production & Operations

Keep the multi-game factory organized, traceable, compliant, and ready for autonomous handoffs.

## Look Outside
- Verify open-source & asset licenses (MIT, CC0, Apache-2.0, custom attributions) remain compliant before every release.
- Ensure external scheduler contracts (`clanker next --format json`) stay backward-compatible and well documented.

## Look Inside
- Audit `lab/config/registry.json`, `lab/config/cycle.json`, `games/<slug>/lab/state.json`, `README.md`, and `.gitignore`.
- Check that no secrets, signing keys, `.godot/` caches, or build binaries are tracked in Git.

## Deliverables & Rules
- Keep game briefs, milestones, and Definition of Done crisp and current before `define` and `release` human gates.
- Resolve stale tasks or orphaned inbox signals so the auto-prompter never stalls.
- Update `lab/config/registry.json` whenever games are added, paused, or sunset.

## Handoff
Update operational docs/ledgers and run `clanker complete` with a clear status summary.

## Source of Truth
Always honor `games/<slug>/lab/memory.json` (Central Game Memory: genre, target user, design_constraints, non_goals, do_not_repeat) and update this agent's `memory.json` when discovering reusable cross-game patterns.
