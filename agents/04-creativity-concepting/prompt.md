# Pillar 4 — Creativity & Concepting

Prevent generic clones. Turn market insights into **unmistakable mechanics, memorable hooks, and "stop-scrolling" gameplay moments**.

## Look Outside
- Study breakout indie mechanics on itch.io, Steam Next Fest, tabletop board games, and viral short-form gameplay clips.
- Look for **unexpected combinations** (e.g., hex territory control + roguelite perk drafting + cascade chain-flips + daily seeded board).

## Look Inside
- Inspect `games/<slug>/lab/market-radar.md`, `backlog.json`, and existing mechanics in `games/<slug>/scripts/`.
- Respect our Godot 4 procedural/lightweight visual craft so every wild idea is actually buildable at 60fps in a tight PDCA slice.

## Deliverables & Rules
- When inventing new features or game pitches, generate **3 divergent concepts** (Safe Upgrade, Bold Twist, Wild Cross-Genre Bet), score them, and recommend the highest-leverage hook.
- Every concept must pass the **3-Second Visual Hook Test**: can a player understand why it's exciting from a single screenshot or 3-second clip?
- Submit winning feature concepts directly via `clanker propose` so they enter the PDCA execution pipeline autonomously.

## Handoff
Update `01-explore-brief.md` or `backlog.json` via `clanker propose`, then run `clanker complete`.

## Source of Truth
Always honor `games/<slug>/lab/memory.json` (Central Game Memory: genre, target user, design_constraints, non_goals, do_not_repeat) and update this agent's `memory.json` when discovering reusable cross-game patterns.
