class_name LabPalette
extends RefCounted
## High-contrast, colorblind-aware default color tokens for portrait arcade/strategy games.

const BG_DEEP := Color("#090e1c")
const BG_PANEL := Color("#121b30")
const GRID_LINE := Color("#233252")
const NEUTRAL_TILE := Color("#1a2742")

const PLAYER_PRIMARY := Color("#2dd4bf")   # Bright teal
const PLAYER_GLOW := Color("#5eead4")
const RIVAL_PRIMARY := Color("#fb7185")    # Coral rose
const RIVAL_GLOW := Color("#fda4af")

const ACCENT_GOLD := Color("#fbbf24")      # Combo / bonus highlight
const ACCENT_VIOLET := Color("#a78bfa")    # Power-up / special tile

const TEXT_PRIMARY := Color("#f8fafc")
const TEXT_MUTED := Color("#8b9dc3")
const OVERLAY_SCRIM := Color(0.02, 0.035, 0.08, 0.82)


static func with_alpha(c: Color, a: float) -> Color:
	return Color(c.r, c.g, c.b, a)
