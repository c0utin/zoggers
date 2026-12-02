# Zoggers Game Lab

A **Godot 4 Multi-Game Factory & Auto-Prompter Laboratory** where specialized AI agents ("clankers") operate across **9 Principal Pillars**, looking both **outside** (market, reference games, store trends, player feedback) and **inside** (codebase, builds, telemetry, prod incidents) to discover, build, fix, release, and evolve mobile portrait + web games.

## Lifecycle & Stage-Gated Autopilot

Every game in the factory moves through one shared 7-stage cycle:

**`Explore → Define → Prototype → Build → Test → Release → Learn`** (loops into Cycle 2+)

- **Autopilot inside stages:** The auto-prompter chains tasks across pillar agents automatically and routes urgent `prod-incident` signals immediately to **Development & Tools → QA, Release & Learning**, preempting routine feature work.
- **Human Approval Gates:** Progression pauses automatically at **`explore`**, **`define`**, and **`release`**, writing a `gate-<stage>.md` brief until you run `approve` or `reject`.

## The 9 Principal Pillars

| # | Pillar | Skill | Core Ownership |
| --- | --- | --- | --- |
| 1 | **Direction & Product** | `.agents/skills/pillar-direction-product` | Audience, platforms, scope, Go/No-Go, roadmap bets |
| 2 | **Research & Validation** | `.agents/skills/pillar-research-validation` | Market & genre research, reference games, risky assumptions |
| 3 | **Game Design** | `.agents/skills/pillar-game-design` | Core loop, rules, balance, mobile UX, accessibility |
| 4 | **Creativity & Concepting** | `.agents/skills/pillar-creativity-concepting` | Themes, settings, hooks, rapid experiments |
| 5 | **Art & Audio Direction** | `.agents/skills/pillar-art-audio-direction` | Visual identity, palette/UI tokens, sound & music direction |
| 6 | **Art & Content Production** | `.agents/skills/pillar-art-content-production` | Sprites, procedural visuals, animations, VFX, UI, audio |
| 7 | **Development & Tools** | `.agents/skills/pillar-dev-tools` | Shared Godot 4 foundation, gameplay code, builds, **prod hotfixes** |
| 8 | **QA, Release & Learning** | `.agents/skills/pillar-qa-release-learning` | Validation, store readiness, launch, telemetry, player feedback |
| 9 | **Production & Operations** | `.agents/skills/pillar-production-ops` | Planning, git hygiene, docs, asset licenses, registry |

## Repository Structure (Monorepo)

```text
.
├── AGENTS.md                         # Always-on Game Lab operating rules
├── agents/                           # Dedicated folder per agent (manifest + prompt + dept memory)
│   ├── orchestrator/                 # Master coordinator
│   ├── 01-direction-product/         # agent.json · prompt.md · memory.json
│   ├── 02-research-validation/       # agent.json · prompt.md · memory.json
│   ├── 03-game-design/               # agent.json · prompt.md · memory.json
│   ├── 04-creativity-concepting/     # agent.json · prompt.md · memory.json
│   ├── 05-art-audio-direction/       # agent.json · prompt.md · memory.json
│   ├── 06-art-content-production/    # agent.json · prompt.md · memory.json
│   ├── 07-dev-tools/                 # agent.json · prompt.md · memory.json
│   ├── 08-qa-release-learning/       # agent.json · prompt.md · memory.json
│   └── 09-production-ops/            # agent.json · prompt.md · memory.json
├── .agents/skills/                   # Antigravity skill shims pointing to agents/<dir>/
├── lab/                              # Shared auto-prompter & studio operations
│   ├── clanker.cmd / .ps1 / .py      # Autonomous PDCA, Lazy Context & Tooling CLIs
│   ├── config/                       # cycle.json · registry.json
│   ├── inbox/                        # Drop zone for prod incidents, market & player feedback
│   ├── templates/                    # memory.json, stage docs, gates, incidents, radar, pdca
│   └── tests/                        # Automated test suites (Python & PowerShell)
├── tools/                            # Lazy Tool Search + Unified Tool Call registry
│   ├── registry.json                 # 18 schema-defined callable tools across 8 categories
│   ├── meta_tools.schema.json        # Drop-in 3-tool schema (tool_search/tool_info/tool_call) for LLM APIs/MCP
│   └── README.md
├── shared/godot/                     # Reusable Godot 4 Lab Kit + sync scripts
└── games/                            # Uniform per-game monorepo packages
    ├── hex-turf/                     # scenes/ · scripts/ · addons/lab_kit/ · tests/ · lab/{memory.json, state.json, backlog.json, docs/, gates/, incidents/, prompts/}
    └── zoggers/                      # scenes/ · scripts/ · addons/lab_kit/ · lab/{memory.json, state.json, backlog.json, docs/, gates/, incidents/, prompts/}
```

## Quickstart & External Scheduler Integration

The auto-prompter is scheduler-agnostic. Hook `clanker next --format json` into cron, GitHub Actions, Task Scheduler, n8n, or any external agent runner:

### Windows (`lab\clanker.cmd` — wraps PowerShell automatically)
```powershell
# 1. Inspect factory status across all games
.\lab\clanker.cmd status

# 2. Generate the next auto-prompt (defaults to token-lean LAZY mode; use -Context full for stateless runners)
.\lab\clanker.cmd next -Game hex-turf
.\lab\clanker.cmd next -Game hex-turf -Format json
.\lab\clanker.cmd next -Game hex-turf -Context full

# 2b. Lazy-load a focused Source-of-Truth slice on demand (keeps context window small!)
.\lab\clanker.cmd context -Game hex-turf -Slice constraints
.\lab\clanker.cmd context -Game hex-turf -Slice runtime
.\lab\clanker.cmd context -Game hex-turf -Slice agent -Pillar game-design

# 2c. Lazy Tool Search -> Tool Info -> Unified Tool Call (zero schema bloat!)
.\lab\clanker.cmd tool-search -Query "godot sync"
.\lab\clanker.cmd tool-info -Tool godot.sync_kit
.\lab\clanker.cmd tool-call -Tool godot.sync_kit -ArgsJson '{"game":"hex-turf"}'
.\lab\clanker.cmd tool-call -Tool game.verify -ArgsJson '{"game":"hex-turf"}'

# 3. Drop an outside or inside signal (prod incidents preempt immediately!)
.\lab\clanker.cmd signal -Game hex-turf -Type prod-incident -Title "Edge tap stalls" -Summary "Repro..."

# 4. Mark a pillar task complete
.\lab\clanker.cmd complete -Game hex-turf -Task prototype-feel-tuning -Notes "Tuned AI curve"

# 5. Inspect or Update a Game's Central Memory (auto-injected into every clanker prompt!)
.\lab\clanker.cmd memory -Game hex-turf -Action show
.\lab\clanker.cmd memory -Game hex-turf -Action add-constraint -Value "Match must finish under 90s"
.\lab\clanker.cmd memory -Game hex-turf -Action add-non-goal -Value "No energy timers"
.\lab\clanker.cmd memory -Game hex-turf -Action add-decision -Value "Keep 37-hex board" -Rationale "Optimal 60s pacing"

# 6. Autonomous Web Radar & PDCA Feature Creation (Plan -> Do -> Check -> Act)
.\lab\clanker.cmd radar -Game hex-turf -Stale
.\lab\clanker.cmd propose -Game hex-turf -Title "Daily Emoji Share" `
  -Hypothesis "Spoiler-free daily share cards drive organic shares" `
  -OutsideEvidence "Daily seeded puzzle games grow via chat shares" `
  -InsideEvidence "DAILY mode already tracks turf split and score" `
  -CheckMetric "Clipboard copy works with zero errors"
.\lab\clanker.cmd pdca-act -Game hex-turf -Feature <feature-id> -Verdict standardize -Notes "Verified"

# 6. Approve or reject human stage gates (explore, define, release)
.\lab\clanker.cmd approve -Game hex-turf -Gate release -Notes "Ready to ship"
.\lab\clanker.cmd reject  -Game hex-turf -Gate release -Notes "Fix store screenshots"

# 8. Audit Monorepo Source-of-Truth Integrity (agents, cycle, Central Memory, Lab Kit sync)
.\lab\clanker.cmd doctor

# 9. Spin up a brand-new game in the factory (auto-creates memory.json + synced Lab Kit)
.\lab\clanker.cmd new-game -Slug drift-dots -Name "Drift Dots" -Pitch "One-thumb drift arcade"
```

### Python 3 (Linux / macOS / WSL / CI)
```bash
python3 lab/clanker.py status
python3 lab/clanker.py next --game hex-turf --format json
python3 lab/clanker.py signal --game hex-turf --type market --title "Trend" --summary "..."
python3 lab/clanker.py complete --game hex-turf --task prototype-feel-tuning --notes "Done"
python3 lab/clanker.py approve --game hex-turf --gate explore --notes "Go"
python3 lab/clanker.py new-game --slug drift-dots --name "Drift Dots"
```

### Scheduler Loop Contract (`next --format json`)
Each scheduled tick calls `clanker next --format json` and switches on `"action"`:
- `"run_agent"` → Feed `"prompt"` (with `"skill_path"` & `"pillar"`) to your agent CLI/LLM worker. When the worker finishes, it calls `clanker complete`.
- `"awaiting_approval"` → Notify you with `"gate_brief"` so you can review and run `clanker approve` or `clanker reject`.
- `"idle"` → Queue a new market scan or spin up a new game with `clanker new-game`.

## Running & Validating Games (Godot 4.3+)

Sync the shared Lab Kit into any game before opening or exporting:
```powershell
.\shared\godot\sync_shared.ps1 -Game hex-turf
```

Open `games/hex-turf/project.godot` or `games/zoggers/project.godot` in Godot 4.3+ and press **Run Project**, or validate headlessly:
```sh
godot --headless --path games/hex-turf --editor --quit
godot --headless --path games/zoggers --editor --quit
```
