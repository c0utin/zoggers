# 02 — Define GDD & Direction Bible: Hex Turf

> **Stage:** Define (Approved for Cycle 1)  
> **Lead Pillars:** Game Design, Art & Audio Direction  
> **Support Pillars:** Direction & Product, Production & Operations

## 1. Core Loop
1. **Scan:** Spot glowing legal adjacent hexes and gold shockwave nodes.
2. **Claim:** Tap one hex to expand turf (+10 pts).
3. **Flank:** Enemy hexes pressured by 2+ player tiles flip (+25 pts each + streak bonus); gold nodes flip *all* adjacent rival hexes (+30 pts).
4. **Counter & Finish:** Rival responds in 0.30s; match ends when board fills or no moves remain, followed by 1-tap rematch.

## 2. Rules, Controls & UX
- **Controls:** Single tap (touch or left mouse click) via `LabTouchInput`.
- **Visual Affordance:** All legal player moves pulse softly with teal outlines; invalid taps safely no-op.
- **Accessibility:** Teal (`#2dd4bf`) vs Coral (`#fb7185`) + Gold (`#fbbf24`) on deep navy (`#090e1c`) for clear contrast.

## 3. Art & Audio Direction
- Uses `LabPalette` tokens and procedural polygon drawing (zero heavy textures).
- Uses `LabSfxSynth`: rising pitch chimes on streak flanks, low counter tone for rival turns, celebratory rise on victory.

## 4. Technical Plan
- Godot 4.3 `gl_compatibility`, `480x854` portrait canvas_items stretch.
- Pure rules in `scripts/hex_grid.gd`, scene controller in `scripts/main.gd`, shared kit in `addons/lab_kit/`.
