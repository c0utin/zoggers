extends Node2D
## Hex Turf — PDCA Cycle 1 Feature-Rich Vertical Slice
## Features driven by live market intelligence:
##  1. Live Flank Preview pips (+N flips) on every legal hex (3-second zero-tutorial readability)
##  2. Multi-wave Chain-Reaction Cascade Flips with wave flashes, floating popups, shake & arpeggios
##  3. Tactical Terrain (Void Walls, Fortified Bastions, Gold Shockwave Nodes)
##  4. RUN Mode (Roguelite escalating rival personalities + between-stage Tactical Perk Draft)
##  5. DAILY Mode (Deterministic UTC YYYY-MM-DD seeded board for daily retention)

enum GameMode { RUN = 0, DAILY = 1 }

const BOARD_RADIUS := 3
const HEX_SIZE := 30.5
const RIVAL_THINK_SEC := 0.28

const PERK_POOL := [
	{"id": "overcharge", "name": "OVERCHARGE", "desc": "+2 Gold Shockwave nodes on each board"},
	{"id": "siege", "name": "SIEGE BREAKERS", "desc": "Crack Fortified Bastions with 2 neighbors"},
	{"id": "surge", "name": "TACTICAL SURGE", "desc": "1x per match: claim 2 hexes in one turn"},
	{"id": "bounty", "name": "CHAIN BOUNTY", "desc": "+15 bonus pts on every flipped hex"},
]

var rng := RandomNumberGenerator.new()
var memory := LabGameMemory.new()
var board_radius: int = BOARD_RADIUS
var hex_size: float = HEX_SIZE
var rival_think_sec: float = RIVAL_THINK_SEC
var base_gold_nodes: int = 3
var hud_title: String = "HEX TURF"

var grid := HexGrid.new(BOARD_RADIUS)
var run_state := LabRunState.new("hex-turf")
var telemetry := LabTelemetryLog.new("hex-turf")
var touch := LabTouchInput.new()
var sfx: LabSfxSynth

var mode: int = GameMode.RUN
var run_stage: int = 1
var run_streak: int = 0
var active_perks: Array[String] = []
var perk_draft_open: bool = false
var perk_choices: Array[Dictionary] = []

var surge_available: bool = false
var surge_armed: bool = false

var is_player_turn: bool = true
var rival_timer: float = 0.0
var pulse_clock: float = 0.0
var shake_time: float = 0.0
var shake_intensity: float = 0.0

var flash_cells: Dictionary = {}   # Vector2i -> float (remaining flash duration; >1.0 means delayed start)
var popups: Array[Dictionary] = [] # {pos: Vector2, text: String, color: Color, age: float, ttl: float}
var legal_previews: Dictionary = {} # Vector2i -> int (predicted enemy flips)

var banner_text := "TAP A GLOWING HEX TO CLAIM"
var outcome_label := ""
var player_won_last: bool = false


func _ready() -> void:
	rng.randomize()
	_apply_central_memory()
	sfx = LabSfxSynth.new()
	add_child(sfx)
	touch.pressed.connect(_on_tap)
	telemetry.record("session_init", memory.telemetry_context())
	_start_run_from_stage_one()


func _apply_central_memory() -> void:
	memory.reload()
	var slug := memory.game_slug("hex-turf")
	hud_title = memory.title("Hex Turf").to_upper()
	board_radius = clampi(memory.get_int("board_radius", BOARD_RADIUS), 2, 4)
	hex_size = memory.get_float("hex_size", HEX_SIZE)
	rival_think_sec = memory.get_float("rival_think_sec", RIVAL_THINK_SEC)
	base_gold_nodes = clampi(memory.get_int("base_gold_nodes", 3), 1, 6)
	grid = HexGrid.new(board_radius)
	run_state = LabRunState.new(slug)
	telemetry = LabTelemetryLog.new(slug)


func _start_run_from_stage_one() -> void:
	mode = GameMode.RUN
	run_stage = 1
	run_streak = 0
	active_perks.clear()
	perk_draft_open = false
	run_state.start_run()
	_setup_stage_board()


func _start_daily_match() -> void:
	mode = GameMode.DAILY
	run_stage = 2
	active_perks.clear()
	perk_draft_open = false
	run_state.start_run()
	_setup_stage_board()


func _setup_stage_board() -> void:
	var extra_boosts := 2 if active_perks.has("overcharge") else 0
	var seed_val := LabRunState.today_seed() if mode == GameMode.DAILY else rng.randi()
	var stage_layout := (LabRunState.today_seed() % 4) + 1 if mode == GameMode.DAILY else run_stage
	grid.setup_board(seed_val, stage_layout, extra_boosts, base_gold_nodes)

	surge_available = active_perks.has("surge")
	surge_armed = false
	is_player_turn = true
	rival_timer = 0.0
	flash_cells.clear()
	popups.clear()
	outcome_label = ""
	player_won_last = false
	_recompute_previews()

	if mode == GameMode.DAILY:
		banner_text = "DAILY BOARD %s" % LabRunState.today_date_key()
	else:
		banner_text = "STAGE %d · VS %s" % [run_stage, _current_rival_name()]

	telemetry.record("match_start", {
		"mode": "daily" if mode == GameMode.DAILY else "run",
		"stage": run_stage,
		"perks": active_perks,
		"seed": seed_val,
	})
	queue_redraw()


func _current_rival_personality() -> int:
	if mode == GameMode.DAILY:
		return HexGrid.AIPersonality.FORTRESS
	return mini(run_stage - 1, HexGrid.AIPersonality.MASTERMIND)


func _current_rival_name() -> String:
	return HexGrid.PERSONALITY_NAMES[_current_rival_personality()]


func _recompute_previews() -> void:
	legal_previews.clear()
	var siege := active_perks.has("siege")
	for m in grid.legal_moves(HexGrid.Owner.PLAYER):
		var prev := grid.preview_move(m, HexGrid.Owner.PLAYER, siege)
		legal_previews[m] = prev.flipped.size()


func _process(delta: float) -> void:
	pulse_clock += delta
	run_state.tick(delta)

	if shake_time > 0.0:
		shake_time = maxf(0.0, shake_time - delta)

	for k in flash_cells.keys():
		flash_cells[k] = float(flash_cells[k]) - delta
		if float(flash_cells[k]) <= 0.0:
			flash_cells.erase(k)

	for i in range(popups.size() - 1, -1, -1):
		var p: Dictionary = popups[i]
		p.age = float(p.age) + delta
		p.pos = Vector2(p.pos.x, p.pos.y - 34.0 * delta)
		popups[i] = p
		if float(p.age) >= float(p.ttl):
			popups.remove_at(i)

	if run_state.phase == LabRunState.Phase.PLAYING and not perk_draft_open and not is_player_turn:
		rival_timer -= delta
		if rival_timer <= 0.0:
			_execute_rival_turn()

	queue_redraw()


func _input(event: InputEvent) -> void:
	touch.feed(event)


func _board_origin() -> Vector2:
	var s := get_viewport_rect().size
	var offset := Vector2.ZERO
	if shake_time > 0.0:
		offset = Vector2(rng.randf_range(-1.0, 1.0), rng.randf_range(-1.0, 1.0)) * shake_intensity * (shake_time / 0.22)
	return Vector2(s.x * 0.5, s.y * 0.53) + offset


func _mode_run_rect(s: Vector2) -> Rect2:
	return Rect2(s.x - 166, 26, 66, 30)


func _mode_daily_rect(s: Vector2) -> Rect2:
	return Rect2(s.x - 94, 26, 70, 30)


func _surge_rect(s: Vector2) -> Rect2:
	return Rect2(s.x * 0.5 - 102, s.y - 122, 204, 34)


func _perk_card_rect(s: Vector2, idx: int) -> Rect2:
	return Rect2(36, s.y * 0.38 + float(idx) * 112.0, s.x - 72, 94)


func _on_tap(pos: Vector2) -> void:
	var s := get_viewport_rect().size

	# Mode switcher pills always reachable
	if _mode_run_rect(s).has_point(pos):
		sfx.play_claim(1)
		_start_run_from_stage_one()
		return
	if _mode_daily_rect(s).has_point(pos):
		sfx.play_claim(2)
		_start_daily_match()
		return

	# Perk Draft overlay between RUN stages
	if perk_draft_open:
		for i in range(perk_choices.size()):
			if _perk_card_rect(s, i).has_point(pos):
				var chosen: Dictionary = perk_choices[i]
				if not active_perks.has(chosen.id):
					active_perks.append(chosen.id)
				perk_draft_open = false
				sfx.play_perk()
				run_stage += 1
				run_state.phase = LabRunState.Phase.PLAYING
				_setup_stage_board()
				return
		return

	# Game Over tap -> next stage draft or rematch
	if run_state.phase == LabRunState.Phase.GAME_OVER:
		if mode == GameMode.RUN and player_won_last:
			_open_perk_draft()
		elif mode == GameMode.DAILY:
			_start_daily_match()
		else:
			_start_run_from_stage_one()
		return

	if not is_player_turn:
		return

	# Optional Surge double-turn toggle
	if surge_available and _surge_rect(s).has_point(pos):
		surge_armed = not surge_armed
		sfx.play_perk()
		banner_text = "SURGE ARMED: PICK 2 HEXES!" if surge_armed else "SURGE READY"
		return

	var coord := HexGrid.pixel_to_axial(pos, hex_size, _board_origin())
	if not legal_previews.has(coord):
		return

	var siege := active_perks.has("siege")
	var res := grid.apply_move(coord, HexGrid.Owner.PLAYER, siege)
	if not res.valid:
		return

	var flipped: Array = res.flipped
	var waves: Array = res.waves
	var bounty := 15 if active_perks.has("bounty") else 0
	var gained := 10 + flipped.size() * (25 + bounty) + (35 if res.was_boost else 0) + maxi(0, waves.size() - 1) * 30

	var origin := _board_origin()
	var tap_px := HexGrid.axial_to_pixel(coord, hex_size, origin)

	if flipped.size() > 0 or res.was_boost:
		var streak := run_state.increment_combo()
		gained += streak * 5
		if waves.size() >= 2 or res.was_boost:
			sfx.play_cascade(waves.size() + 1)
			shake_time = 0.22
			shake_intensity = 6.5 if res.was_boost else 4.5
		else:
			sfx.play_claim(streak)
		if waves.size() >= 2:
			banner_text = "CASCADE x%d! +%d" % [waves.size(), gained]
		elif res.was_boost:
			banner_text = "GOLD SHOCKWAVE! +%d" % gained
		else:
			banner_text = "FLANK x%d! +%d" % [flipped.size(), gained]
	else:
		run_state.reset_combo()
		sfx.play_claim(0)
		banner_text = "TURF CLAIMED +%d" % gained

	run_state.add_score(gained)
	flash_cells[coord] = 0.34
	_spawn_popup(tap_px, "+%d" % gained, LabPalette.ACCENT_GOLD if (res.was_boost or waves.size() >= 2) else LabPalette.PLAYER_GLOW)

	for w_idx in range(waves.size()):
		var w_cells: Array = waves[w_idx]
		for f in w_cells:
			flash_cells[f] = 0.38 + float(w_idx) * 0.14
			if w_idx >= 1:
				_spawn_popup(HexGrid.axial_to_pixel(f, hex_size, origin), "CHAIN!", LabPalette.ACCENT_GOLD)

	telemetry.record("player_move", {
		"flips": flipped.size(),
		"cascade_depth": waves.size(),
		"was_boost": res.was_boost,
		"gained": gained,
	})

	if _check_match_end():
		return

	# Consume Surge for immediate bonus turn!
	if surge_armed:
		surge_armed = false
		surge_available = false
		_recompute_previews()
		if not legal_previews.is_empty():
			banner_text = "SURGE BONUS MOVE!"
			is_player_turn = true
			return

	if grid.legal_moves(HexGrid.Owner.RIVAL).is_empty():
		banner_text = "RIVAL TRAPPED — YOUR TURN!"
		_recompute_previews()
		is_player_turn = true
	else:
		legal_previews.clear()
		is_player_turn = false
		rival_timer = rival_think_sec


func _spawn_popup(pos: Vector2, text: String, color: Color) -> void:
	popups.append({"pos": pos, "text": text, "color": color, "age": 0.0, "ttl": 0.85})


func _execute_rival_turn() -> void:
	var move := grid.choose_rival_move(rng, _current_rival_personality(), active_perks.has("siege"))
	if move.x != 999:
		var res := grid.apply_move(move, HexGrid.Owner.RIVAL, false)
		if res.valid:
			sfx.play_rival()
			flash_cells[move] = 0.34
			for f in res.flipped:
				flash_cells[f] = 0.42
			if res.flipped.size() >= 2:
				shake_time = 0.16
				shake_intensity = 3.5

	if _check_match_end():
		return

	_recompute_previews()
	if legal_previews.is_empty():
		if grid.legal_moves(HexGrid.Owner.RIVAL).is_empty():
			_finish_match()
		else:
			rival_timer = rival_think_sec
	else:
		is_player_turn = true


func _check_match_end() -> bool:
	var counts := grid.score_counts()
	var p_moves := grid.legal_moves(HexGrid.Owner.PLAYER)
	var r_moves := grid.legal_moves(HexGrid.Owner.RIVAL)
	if counts.neutral == 0 or (p_moves.is_empty() and r_moves.is_empty()):
		_finish_match()
		return true
	return false


func _finish_match() -> void:
	var counts := grid.score_counts()
	if counts.player > counts.rival:
		player_won_last = true
		run_state.add_score(counts.player * 12)
		if mode == GameMode.RUN:
			run_streak += 1
			run_state.record_streak(run_streak)
			outcome_label = "STAGE %d CLEARED!" % run_stage
		else:
			outcome_label = "DAILY CONQUERED!"
		sfx.play_win()
	elif counts.player == counts.rival:
		player_won_last = false
		outcome_label = "DEADLOCK DRAW"
		sfx.play_claim(2)
	else:
		player_won_last = false
		outcome_label = "RIVAL DOMINATES"
		sfx.play_lose()

	if mode == GameMode.DAILY:
		run_state.record_daily_score(LabRunState.today_date_key(), run_state.score)

	run_state.end_run()
	telemetry.record("match_end", {
		"mode": "daily" if mode == GameMode.DAILY else "run",
		"stage": run_stage,
		"won": player_won_last,
		"player_hexes": counts.player,
		"rival_hexes": counts.rival,
		"score": run_state.score,
		"streak": run_streak,
		"duration_sec": snappedf(run_state.elapsed, 0.1),
	})


func _open_perk_draft() -> void:
	perk_choices.clear()
	var available: Array[Dictionary] = []
	for p in PERK_POOL:
		if not active_perks.has(p.id):
			available.append(p)
	if available.is_empty():
		run_stage += 1
		run_state.phase = LabRunState.Phase.PLAYING
		_setup_stage_board()
		return
	for _i in range(mini(2, available.size())):
		var idx := rng.randi_range(0, available.size() - 1)
		perk_choices.append(available[idx])
		available.remove_at(idx)
	perk_draft_open = true
	sfx.play_perk()


func _hex_polygon(center: Vector2, radius: float) -> PackedVector2Array:
	var pts := PackedVector2Array()
	for i in range(6):
		var angle := deg_to_rad(60.0 * float(i) - 30.0)
		pts.append(center + Vector2(cos(angle), sin(angle)) * radius)
	return pts


func _draw() -> void:
	var s := get_viewport_rect().size
	var origin := _board_origin()
	var counts := grid.score_counts()
	var pulse := 0.5 + 0.5 * sin(pulse_clock * 5.2)

	# Top HUD
	draw_string(ThemeDB.fallback_font, Vector2(24, 46), hud_title, HORIZONTAL_ALIGNMENT_LEFT, -1, 19, LabPalette.TEXT_MUTED)
	draw_string(ThemeDB.fallback_font, Vector2(24, 92), str(run_state.score), HORIZONTAL_ALIGNMENT_LEFT, -1, 40, LabPalette.TEXT_PRIMARY)
	var sub_best := "DAILY BEST %d" % run_state.daily_best if mode == GameMode.DAILY else "BEST %d · STREAK %d" % [run_state.best_score, run_state.best_streak]
	draw_string(ThemeDB.fallback_font, Vector2(s.x - 230, 88), sub_best, HORIZONTAL_ALIGNMENT_RIGHT, 206, 12, LabPalette.TEXT_MUTED)

	# RUN / DAILY mode pills
	var run_r := _mode_run_rect(s)
	var day_r := _mode_daily_rect(s)
	draw_rect(run_r, LabPalette.PLAYER_PRIMARY if mode == GameMode.RUN else LabPalette.BG_PANEL)
	draw_rect(day_r, LabPalette.ACCENT_GOLD if mode == GameMode.DAILY else LabPalette.BG_PANEL)
	draw_string(ThemeDB.fallback_font, Vector2(run_r.position.x, run_r.position.y + 20), "RUN", HORIZONTAL_ALIGNMENT_CENTER, run_r.size.x, 12, LabPalette.BG_DEEP if mode == GameMode.RUN else LabPalette.TEXT_MUTED)
	draw_string(ThemeDB.fallback_font, Vector2(day_r.position.x, day_r.position.y + 20), "DAILY", HORIZONTAL_ALIGNMENT_CENTER, day_r.size.x, 12, LabPalette.BG_DEEP if mode == GameMode.DAILY else LabPalette.TEXT_MUTED)

	# Territory tug-of-war bar
	var bar_rect := Rect2(24, 114, s.x - 48, 13)
	draw_rect(bar_rect, LabPalette.NEUTRAL_TILE)
	var total := maxf(1.0, float(counts.total))
	var p_w := bar_rect.size.x * (float(counts.player) / total)
	var r_w := bar_rect.size.x * (float(counts.rival) / total)
	draw_rect(Rect2(bar_rect.position.x, bar_rect.position.y, p_w, bar_rect.size.y), LabPalette.PLAYER_PRIMARY)
	draw_rect(Rect2(bar_rect.position.x + bar_rect.size.x - r_w, bar_rect.position.y, r_w, bar_rect.size.y), LabPalette.RIVAL_PRIMARY)
	draw_string(ThemeDB.fallback_font, Vector2(24, 146), "YOU %d" % counts.player, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, LabPalette.PLAYER_GLOW)
	var mid_tag := "VS %s" % _current_rival_name()
	draw_string(ThemeDB.fallback_font, Vector2(0, 146), mid_tag, HORIZONTAL_ALIGNMENT_CENTER, s.x, 12, LabPalette.TEXT_MUTED)
	draw_string(ThemeDB.fallback_font, Vector2(s.x - 124, 146), "RIVAL %d" % counts.rival, HORIZONTAL_ALIGNMENT_RIGHT, 100, 13, LabPalette.RIVAL_GLOW)

	# Active perks strip
	if not active_perks.is_empty():
		var perk_str := "PERKS: " + ", ".join(active_perks).to_upper()
		draw_string(ThemeDB.fallback_font, Vector2(0, 168), perk_str, HORIZONTAL_ALIGNMENT_CENTER, s.x, 11, LabPalette.ACCENT_VIOLET)

	# Hex board rendering
	for coord in grid.cells.keys():
		var owner: int = grid.cells[coord]
		var center := HexGrid.axial_to_pixel(coord, hex_size, origin)
		if owner == HexGrid.Owner.WALL:
			var w_poly := _hex_polygon(center, hex_size - 5.0)
			draw_colored_polygon(w_poly, LabPalette.BG_DEEP)
			var w_closed := w_poly.duplicate()
			w_closed.append(w_poly[0])
			draw_polyline(w_closed, LabPalette.with_alpha(LabPalette.GRID_LINE, 0.45), 1.4, true)
			continue

		var fill := LabPalette.NEUTRAL_TILE
		var border := LabPalette.GRID_LINE
		var is_legal := legal_previews.has(coord) and is_player_turn and run_state.phase == LabRunState.Phase.PLAYING and not perk_draft_open
		var preview_flips: int = int(legal_previews.get(coord, 0))

		if owner == HexGrid.Owner.PLAYER:
			fill = LabPalette.PLAYER_PRIMARY
			border = LabPalette.PLAYER_GLOW
		elif owner == HexGrid.Owner.RIVAL:
			fill = LabPalette.RIVAL_PRIMARY
			border = LabPalette.RIVAL_GLOW
		elif is_legal:
			var accent := LabPalette.ACCENT_GOLD if preview_flips > 0 else LabPalette.PLAYER_PRIMARY
			fill = LabPalette.NEUTRAL_TILE.lerp(accent, 0.16 + 0.16 * pulse)
			border = LabPalette.with_alpha(accent, 0.62 + 0.35 * pulse)

		var scale_boost := 0.0
		if flash_cells.has(coord):
			scale_boost = clampf(float(flash_cells[coord]) * 4.0, 0.0, 2.5)
		var poly := _hex_polygon(center, hex_size - 2.6 + scale_boost)
		draw_colored_polygon(poly, fill)
		var closed := poly.duplicate()
		closed.append(poly[0])
		draw_polyline(closed, border, 2.0, true)

		# Fortified Bastion shield diamond
		if grid.fortified.get(coord, false):
			var d := 7.0
			var diamond := PackedVector2Array([
				center + Vector2(0, -d), center + Vector2(d, 0),
				center + Vector2(0, d), center + Vector2(-d, 0), center + Vector2(0, -d)
			])
			draw_polyline(diamond, LabPalette.TEXT_PRIMARY, 2.0, true)

		# Gold Shockwave node
		if grid.boosts.get(coord, false):
			draw_circle(center, 7.5 + 1.4 * pulse, LabPalette.ACCENT_GOLD)
			draw_circle(center, 3.2, LabPalette.BG_DEEP)

		# Live Flank Preview badge (+N predicted enemy flips!)
		if is_legal and preview_flips > 0:
			var badge_y := center.y + (17.0 if grid.boosts.get(coord, false) else 5.0)
			draw_string(ThemeDB.fallback_font, Vector2(center.x - 16, badge_y), "+%d" % preview_flips, HORIZONTAL_ALIGNMENT_CENTER, 32, 13, LabPalette.ACCENT_GOLD)

		if flash_cells.has(coord):
			var a := clampf(float(flash_cells[coord]) * 1.4, 0.0, 0.65)
			draw_colored_polygon(_hex_polygon(center, hex_size - 3.6), Color(1, 1, 1, a))

	# Floating score/chain popups
	for p in popups:
		var alpha := clampf(1.0 - float(p.age) / float(p.ttl), 0.0, 1.0)
		draw_string(ThemeDB.fallback_font, Vector2(p.pos.x - 45, p.pos.y), str(p.text), HORIZONTAL_ALIGNMENT_CENTER, 90, 15, LabPalette.with_alpha(p.color, alpha))

	# Optional Surge button
	if surge_available and run_state.phase == LabRunState.Phase.PLAYING and not perk_draft_open:
		var sr := _surge_rect(s)
		draw_rect(sr, LabPalette.ACCENT_VIOLET if surge_armed else LabPalette.BG_PANEL)
		draw_rect(sr, LabPalette.ACCENT_VIOLET, false, 2.0)
		var stxt := "SURGE ARMED (2x TURN)" if surge_armed else "ACTIVATE SURGE (1x)"
		draw_string(ThemeDB.fallback_font, Vector2(sr.position.x, sr.position.y + 22), stxt, HORIZONTAL_ALIGNMENT_CENTER, sr.size.x, 13, LabPalette.BG_DEEP if surge_armed else LabPalette.TEXT_PRIMARY)

	# Bottom status callout
	draw_string(ThemeDB.fallback_font, Vector2(0, s.y - 68), banner_text, HORIZONTAL_ALIGNMENT_CENTER, s.x, 14, LabPalette.TEXT_PRIMARY)
	draw_string(ThemeDB.fallback_font, Vector2(0, s.y - 42), "GOLD = SHOCKWAVE  ·  DIAMOND = BASTION  ·  +N = FLIP PREVIEW", HORIZONTAL_ALIGNMENT_CENTER, s.x, 10, LabPalette.TEXT_MUTED)

	# Perk Draft overlay
	if perk_draft_open:
		draw_rect(Rect2(Vector2.ZERO, s), LabPalette.OVERLAY_SCRIM)
		draw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.28), "STAGE %d VICTORY!" % run_stage, HORIZONTAL_ALIGNMENT_CENTER, s.x, 28, LabPalette.PLAYER_GLOW)
		draw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.33), "CHOOSE 1 TACTICAL PERK FOR STAGE %d" % (run_stage + 1), HORIZONTAL_ALIGNMENT_CENTER, s.x, 13, LabPalette.TEXT_MUTED)
		for i in range(perk_choices.size()):
			var card := _perk_card_rect(s, i)
			var perk: Dictionary = perk_choices[i]
			draw_rect(card, LabPalette.BG_PANEL)
			draw_rect(card, LabPalette.ACCENT_GOLD, false, 2.0)
			draw_string(ThemeDB.fallback_font, Vector2(card.position.x + 18, card.position.y + 36), str(perk.name), HORIZONTAL_ALIGNMENT_LEFT, -1, 18, LabPalette.ACCENT_GOLD)
			draw_string(ThemeDB.fallback_font, Vector2(card.position.x + 18, card.position.y + 66), str(perk.desc), HORIZONTAL_ALIGNMENT_LEFT, -1, 13, LabPalette.TEXT_PRIMARY)
		return

	# End overlay
	if run_state.phase == LabRunState.Phase.GAME_OVER:
		draw_rect(Rect2(Vector2.ZERO, s), LabPalette.OVERLAY_SCRIM)
		draw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.41), outcome_label, HORIZONTAL_ALIGNMENT_CENTER, s.x, 30, LabPalette.TEXT_PRIMARY)
		draw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.48), "TURF %d - %d  ·  SCORE %d" % [counts.player, counts.rival, run_state.score], HORIZONTAL_ALIGNMENT_CENTER, s.x, 17, LabPalette.PLAYER_GLOW)
		var cta := "TAP TO DRAFT PERK & ADVANCE" if (mode == GameMode.RUN and player_won_last) else "TAP ANYWHERE FOR REMATCH"
		draw_string(ThemeDB.fallback_font, Vector2(0, s.y * 0.56), cta, HORIZONTAL_ALIGNMENT_CENTER, s.x, 14, LabPalette.ACCENT_GOLD if player_won_last else LabPalette.TEXT_MUTED)
