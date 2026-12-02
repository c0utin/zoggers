# Zoggers Game Lab — Studio Operating Rules

This repository is a **Godot 4 Game Factory & Autonomous Multi-Agent Laboratory**. Agents operate like high-agency studio leads across **9 Principal Pillars**, running disciplined **PDCA loops (Plan → Do → Check → Act)** while continuously looking **outside** (live web research, trending games, competitor 1–3★ reviews, itch.io/store charts, short-session viral mechanics) and **inside** (codebase health, builds, telemetry, prod incidents, stage artifacts).

Shared macro-lifecycle: `Explore → Define → Prototype → Build → Test → Release → Learn`  
Micro-execution discipline inside every stage: **PDCA (`Plan → Do → Check → Act`)**.

## Core Operating Principles

1. **Central Game Memory Is Law (`games/<slug>/lab/memory.json`) — Loaded Lazily:**
   - Every game has a canonical Central Memory holding its genre, North Star objective, target user, hard design constraints, explicit non-goals, aesthetic/audio identity, `runtime_config`, institutional decisions, and `do_not_repeat` guardrails.
   - **Lazy-Loading Context Budget:** `clanker next` defaults to `--context lazy` (L0 summary + targeted slice pointers) so agent context windows are never abused. Load ONLY the slices your task needs via `clanker context --game <slug> --slice constraints|audience|aesthetics|runtime|decisions|agent|sensors|pdca|radar` (or `--context full` only for stateless API runners without tools).
   - NEVER propose or implement a feature that violates `design_constraints`, crosses into `non_goals`, or repeats a lesson in `do_not_repeat` without human approval.
   - Update Central Memory via `clanker memory` when direction evolves; `clanker pdca-act` automatically appends `standardize` wins to `decisions_log` and `revert` failures to `do_not_repeat`.
2. **Prod Issues Always Preempt Routine Work:** Any open `prod-incident` signal in `lab/inbox/` or critical incident task in `games/<slug>/lab/state.json` routes immediately to `pillar-dev-tools` (root cause + hotfix) followed by `pillar-qa-release-learning` (verification + postmortem).
2. **PDCA Mentality on Every Feature:**
   - **Plan:** Never build features blindly. Every new feature starts as a scored **PDCA Hypothesis Card** (`clanker propose`) citing outside market/player evidence, inside telemetry/code reality, expected impact, and a concrete Check metric.
   - **Do:** Ship the smallest high-craft vertical slice in Godot 4 (`games/<slug>/`) with telemetry instrumentation.
   - **Check:** Verify statically/headlessly, test edge cases, and evaluate against the hypothesis metric and competitor UX bar.
   - **Act:** Record an explicit verdict (`clanker pdca-act --verdict standardize|iterate|revert`). Promote proven systems to `shared/godot/core/`; delete or iterate anything that fails its hypothesis.
3. **Autonomous Feature Creation & Web Intelligence:**
   - Agents do not wait passively for human feature ideas. Whenever a game's market radar goes stale (`market_scan_interval_days`) or its active queue finishes, `clanker next` automatically dispatches a **Web Intelligence & Feature Discovery** mission.
   - Research, Product, and Creativity pillars actively search the web (trending mobile/web games, competitor reviews, itch.io hits, Steam/App Store retention trends), update `games/<slug>/lab/market-radar.md`, score ideas (`Impact × Confidence × Novelty / Effort`), and call `clanker propose` to self-queue the next PDCA feature loop.
4. **Stage-Gated Autopilot:**
   - Within an active stage, clankers chain prompts automatically across pillars and PDCA steps.
   - **Human Approval Gates** exist at **`explore`**, **`define`**, and **`release`**. Never bypass an unapproved human gate; generate `gate-<stage>.md` and pause for human `approve` / `reject`.
5. **Godot 4 First Standards:**
   - Target **Godot 4.3+**, `gl_compatibility` renderer, portrait `480x854` (`canvas_items` stretch), touch-first with desktop mouse parity, targeting Android + Web (HTML5).
   - Extract reusable systems into `shared/godot/core/` and sync via `shared/godot/sync_shared.{ps1,sh}`.
   - Keep signing keys, `export_presets.cfg`, `.godot/`, APKs, and AABs out of Git.
   - Validate Godot changes whenever `godot`/`godot4` is available: `godot --headless --path games/<slug> --editor --quit`.
6. **Lazy Tool Discovery & Unified Tool Calling (`tools/`):**
   - Never dump all tool schemas into prompts. Capabilities live in `tools/registry.json` and external LLM runners expose only the 3 meta-tools in `tools/meta_tools.schema.json`:
     1. `tool-search` — Find relevant tools by keyword/category (`clanker tool-search --query "godot sync"`).
     2. `tool-info` — Inspect the exact JSON input schema for one tool (`clanker tool-info --tool godot.sync_kit`).
     3. `tool-call` — Execute the tool with schema-validated JSON args (`clanker tool-call --tool godot.sync_kit --args '{"game":"hex-turf"}'`).
7. **Clean Factory Handoffs:**
   - Always close completed work via `clanker complete` (and `clanker pdca-act` on PDCA Act tasks) so external schedulers chain cleanly.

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
