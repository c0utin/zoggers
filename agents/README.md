# Game Lab Agents Directory (`agents/`)

Every studio agent owns its own self-contained folder so prompts, manifests, sensors, KPIs, and department-level learnings live cleanly in one place:

```text
agents/
├── orchestrator/                 # Master coordinator (routing, PDCA, gates)
├── 01-direction-product/         # Pillar 1 — Audience, platform, scope, PDCA bets
├── 02-research-validation/       # Pillar 2 — Live web intelligence, trends, reviews
├── 03-game-design/               # Pillar 3 — Core loop, rules, balance, mobile UX
├── 04-creativity-concepting/     # Pillar 4 — Themes, twists, cross-genre mashups
├── 05-art-audio-direction/       # Pillar 5 — Visual/audio identity, palette & UI system
├── 06-art-content-production/    # Pillar 6 — Sprites, procedural VFX, animations, SFX
├── 07-dev-tools/                 # Pillar 7 — Godot 4 foundations, code, builds, hotfixes
├── 08-qa-release-learning/       # Pillar 8 — Validation, store readiness, telemetry, retro
└── 09-production-ops/            # Pillar 9 — Planning, git hygiene, licenses, registry
```

## Standard Files Inside Each Agent Directory
- `agent.json` — Machine-readable manifest (`id`, `number`, `name`, `role`, `mission`, `inside_sensors`, `outside_sensors`, `owns_stages`, `supports_stages`, `kpis`) loaded dynamically by `lab/clanker.py` and `lab/clanker.ps1`.
- `prompt.md` — Canonical role playbook & operating instructions (referenced by both the auto-prompter and `.agents/skills/<skill>/SKILL.md`).
- `memory.json` — Department-level cross-game memory (reusable heuristics, playbooks, and studio lessons learned across all games, complementing each game's Central Memory at `games/<slug>/lab/memory.json`).
