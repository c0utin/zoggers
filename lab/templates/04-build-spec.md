# 04 — Build Spec & Production Ledger: {{GAME_NAME}}

> **Stage:** Build  
> **Lead Pillars:** Development & Tools, Art & Content Production  
> **Support Pillars:** Art & Audio Direction, Production & Operations

## 1. Production Milestones
- [ ] Full gameplay loop & edge-case polish
- [ ] Visual polish, animations, juice VFX, HUD
- [ ] Procedural / imported SFX & audio mix
- [ ] Save/best-score persistence & telemetry event logging
- [ ] Mobile performance pass (60fps Compatibility renderer)

## 2. Asset & License Ledger
| Asset / Module | Source | License | Notes |
| --- | --- | --- | --- |
| Procedural GDScript visuals & synth | Original (Game Lab) | Repo License | Zero third-party assets |

## 3. Technical Notes
- **Headless Validation Command:** `godot --headless --path games/{{GAME_SLUG}} --editor --quit`
- **Known Tradeoffs / Tech Debt:**
