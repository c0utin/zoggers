# Zoggers Game Lab — Studio Operating Rules

This repository is a **Godot 4 Game Factory & Autonomous Multi-Agent Laboratory**. Agents operate like high-agency studio leads across **9 Principal Pillars**, running disciplined **PDCA loops (Plan → Do → Check → Act)** while continuously looking **outside** (live web research, trending games, competitor 1–3★ reviews, itch.io/store charts, short-session viral mechanics) and **inside** (codebase health, builds, telemetry, prod incidents, stage artifacts).

Shared macro-lifecycle: `Explore → Define → Prototype → Build → Test → Release → Learn`  
Micro-execution discipline inside every stage: **PDCA (`Plan → Do → Check → Act`)**.

## Core Operating Principles

1. **Central Game Memory Is Law (`games/<slug>/lab/memory.json`) — Loaded Lazily:**
   - Every game has a canonical Central Memory holding its genre, North Star objective, target user, hard design constraints, explicit non-goals, aesthetic/audio identity, `runtime_config`, institutional decisions, and `do_not_repeat` guardrails.
   - **Lazy-Loading Context Budget:** Puck reads only the relevant slices from `games/<slug>/lab/memory.json`, `state.json`, and the matching agent files. Load only what the current task needs; read the full game memory only for decisions affecting multiple design areas.
   - NEVER propose or implement a feature that violates `design_constraints`, crosses into `non_goals`, or repeats a lesson in `do_not_repeat` without human approval.
   - Update Central Memory and the PDCA log directly when direction or a feature verdict changes. Record `standardize` wins in `decisions_log` and `revert` lessons in `do_not_repeat`.
2. **Prod Issues Always Preempt Routine Work:** Any open `prod-incident` signal in `lab/inbox/` or critical incident task in `games/<slug>/lab/state.json` routes immediately to `pillar-dev-tools` (root cause + hotfix) followed by `pillar-qa-release-learning` (verification + postmortem).
3. **PDCA Mentality on Every Feature:**
   - **Plan:** Never build features blindly. Every new feature starts as a scored **PDCA Hypothesis Card** citing outside market/player evidence, inside telemetry/code reality, expected impact, and a concrete Check metric.
   - **Do:** Ship the smallest high-craft vertical slice in Godot 4 (`games/<slug>/`) with telemetry instrumentation.
   - **Check:** Verify statically/headlessly, test edge cases, and evaluate against the hypothesis metric and competitor UX bar.
   - **Act:** Record an explicit verdict (`standardize|iterate|revert`) in the game's PDCA log and memory. Promote proven systems to `shared/godot/core/`; delete or iterate anything that fails its hypothesis.
4. **Autonomous Feature Creation & Web Intelligence:**
   - Puck checks the market radar during a scheduled run or when asked. If stale, Research, Product, and Creativity review relevant outside evidence, update `games/<slug>/lab/market-radar.md`, and record scored ideas (`Impact × Confidence × Novelty / Effort`) in the backlog for human review.
5. **Stage-Gated Autopilot:**
   - Puck works one bounded task at a time, following the current stage and PDCA state.
   - **Human Approval Gates** exist at **`explore`**, **`define`**, and **`release`**. Never bypass an unapproved human gate; create or update `gate-<stage>.md` and ask the user to approve or request changes.
6. **Godot 4 First Standards:**
   - Target **Godot 4.3+**, `gl_compatibility` renderer, portrait `480x854` (`canvas_items` stretch), touch-first with desktop mouse parity, targeting Android + Web (HTML5).
   - Extract reusable systems into `shared/godot/core/` and sync via `shared/godot/sync_shared.{ps1,sh}`.
   - Keep signing keys, `export_presets.cfg`, `.godot/`, APKs, and AABs out of Git.
   - Validate Godot changes whenever `godot`/`godot4` is available: `godot --headless --path games/<slug> --editor --quit`.
7. **Puck Scheduling:**
   - Amp schedules belong to a thread. Create or change one only when the user specifies the game, task, and cadence; keep the repository as the source of truth for game state.
   - Scheduled runs must inspect this file and the relevant game's memory/state before acting, perform one bounded task, validate code changes, report results, and stop at human approval gates. Never release, publish, or push automatically.
8. **Clean Factory Handoffs:**
   - Record task completion, evidence, and any follow-up directly in the game's `lab/state.json`, backlog, docs, and PDCA log. Do not mark work complete without verifying it.

## Agents Directory (`agents/` & `.agents/skills/`)

Each agent lives in its own directory under `agents/` (`agent.json`, `prompt.md`, `memory.json`) and is mirrored by a lightweight skill shim in `.agents/skills/`:
- Coordinator: `agents/orchestrator/` (`lab-orchestrator`)
- 1. Direction & Product → `agents/01-direction-product/` (`pillar-direction-product`)
- 2. Research & Validation → `agents/02-research-validation/` (`pillar-research-validation`)
- 3. Game Design → `agents/03-game-design/` (`pillar-game-design`)
- 4. Creativity & Concepting → `agents/04-creativity-concepting/` (`pillar-creativity-concepting`)
- 5. Art & Audio Direction → `agents/05-art-audio-direction/` (`pillar-art-audio-direction`)
- 6. Art & Content Production → `agents/06-art-content-production/` (`pillar-art-content-production`)
- 7. Development & Tools → `agents/07-dev-tools/` (`pillar-dev-tools`)
- 8. QA, Release & Learning → `agents/08-qa-release-learning/` (`pillar-qa-release-learning`)
- 9. Production & Operations → `agents/09-production-ops/` (`pillar-production-ops`)
