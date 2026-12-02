class_name HexGrid
extends RefCounted
## Pure axial hex-grid math, terrain archetypes, chain-reaction cascade flips,
## live move previews, and multi-personality tactical AI for Hex Turf.

enum Owner { NEUTRAL = 0, PLAYER = 1, RIVAL = 2, WALL = 3 }
enum AIPersonality { SCOUT = 0, FLANKER = 1, FORTRESS = 2, MASTERMIND = 3 }

const DIRS: Array[Vector2i] = [
	Vector2i(1, 0),
	Vector2i(1, -1),
	Vector2i(0, -1),
	Vector2i(-1, 0),
	Vector2i(-1, 1),
	Vector2i(0, 1),
]

const PERSONALITY_NAMES := ["SCOUT", "FLANKER", "FORTRESS", "MASTERMIND"]

var radius: int = 3
var cells: Dictionary = {}      # Vector2i -> int (Owner)
var boosts: Dictionary = {}     # Vector2i -> bool (Gold Shockwave node)
var fortified: Dictionary = {}  # Vector2i -> bool (Bastion hex: needs 3 pressure or shockwave)


func _init(p_radius: int = 3) -> void:
	radius = p_radius
	setup_board(1, 1, 0)


func duplicate_grid() -> HexGrid:
	var copy := HexGrid.new(radius)
	copy.cells = cells.duplicate()
	copy.boosts = boosts.duplicate()
	copy.fortified = fortified.duplicate()
	return copy


func setup_board(seed_val: int, stage_num: int = 1, extra_boosts: int = 0, base_boosts: int = 3) -> void:
	var rng := RandomNumberGenerator.new()
	rng.seed = seed_val

	cells.clear()
	boosts.clear()
	fortified.clear()

	for q in range(-radius, radius + 1):
		var r1 := maxi(-radius, -q - radius)
		var r2 := mini(radius, -q + radius)
		for r in range(r1, r2 + 1):
			cells[Vector2i(q, r)] = Owner.NEUTRAL

	# Symmetric starting anchors
	var player_start := Vector2i(-radius + 1, radius - 1)
	var rival_start := Vector2i(radius - 1, -radius + 1)
	cells[player_start] = Owner.PLAYER
	cells[rival_start] = Owner.RIVAL

	# Stage-driven symmetric Void/Wall chokepoints (never blocking anchors or center)
	var layout_idx := (stage_num - 1) % 4
	var wall_pairs: Array[Vector2i] = []
	if layout_idx == 1:
		# Twin Bridges
		wall_pairs = [Vector2i(0, -1), Vector2i(1, -2)]
	elif layout_idx == 2:
		# Fortress Ring
		wall_pairs = [Vector2i(1, 0), Vector2i(0, -2)]
	elif layout_idx == 3:
		# Shattered Core
		wall_pairs = [Vector2i(1, -1), Vector2i(-1, -1), Vector2i(2, -1)]

	for w in wall_pairs:
		var mirror := Vector2i(-w.x, -w.y)
		if cells.has(w) and w != player_start and w != rival_start:
			cells[w] = Owner.WALL
		if cells.has(mirror) and mirror != player_start and mirror != rival_start:
			cells[mirror] = Owner.WALL

	# Place 2-4 Fortified Bastions symmetrically on Stage 2+
	var bastion_pairs := 0 if stage_num <= 1 else mini(2, stage_num - 1)
	var neutral_half: Array[Vector2i] = []
	for coord in cells.keys():
		if cells[coord] == Owner.NEUTRAL and coord != Vector2i.ZERO:
			if coord.x > 0 or (coord.x == 0 and coord.y > 0):
				var m := Vector2i(-coord.x, -coord.y)
				if cells.get(m, Owner.WALL) == Owner.NEUTRAL:
					neutral_half.append(coord)

	for _b in range(bastion_pairs):
		if neutral_half.is_empty():
			break
		var idx := rng.randi_range(0, neutral_half.size() - 1)
		var c: Vector2i = neutral_half[idx]
		neutral_half.remove_at(idx)
		fortified[c] = true
		fortified[Vector2i(-c.x, -c.y)] = true

	# Place Gold Shockwave nodes (center + symmetric or inner-ring contested spots)
	var boost_target := base_boosts + extra_boosts
	if cells.get(Vector2i.ZERO, Owner.WALL) == Owner.NEUTRAL:
		boosts[Vector2i.ZERO] = true
		boost_target -= 1

	var boost_candidates: Array[Vector2i] = []
	for coord in cells.keys():
		if cells[coord] == Owner.NEUTRAL and not boosts.get(coord, false) and not fortified.get(coord, false):
			if hex_distance(coord, Vector2i.ZERO) <= radius - 1:
				boost_candidates.append(coord)

	while boost_target > 0 and not boost_candidates.is_empty():
		var idx := rng.randi_range(0, boost_candidates.size() - 1)
		var chosen: Vector2i = boost_candidates[idx]
		boost_candidates.remove_at(idx)
		boosts[chosen] = true
		boost_target -= 1


func hex_distance(a: Vector2i, b: Vector2i) -> int:
	var dq := a.x - b.x
	var dr := a.y - b.y
	return (absi(dq) + absi(dq + dr) + absi(dr)) / 2


func neighbors(coord: Vector2i) -> Array[Vector2i]:
	var out: Array[Vector2i] = []
	for d in DIRS:
		var n := coord + d
		if cells.has(n) and cells[n] != Owner.WALL:
			out.append(n)
	return out


func legal_moves(actor: int) -> Array[Vector2i]:
	var moves: Dictionary = {}
	for coord in cells.keys():
		if cells[coord] != actor:
			continue
		for n in neighbors(coord):
			if cells[n] == Owner.NEUTRAL:
				moves[n] = true
	var out: Array[Vector2i] = []
	for k in moves.keys():
		out.append(k)
	return out


func _pressure_needed(coord: Vector2i, siege_perk: bool) -> int:
	if fortified.get(coord, false):
		return 2 if siege_perk else 3
	return 2


func preview_move(coord: Vector2i, actor: int, siege_perk: bool = false) -> Dictionary:
	## Non-destructive simulation returning exact cascade flip count & affected hexes.
	var sim := duplicate_grid()
	return sim.apply_move(coord, actor, siege_perk)


func apply_move(coord: Vector2i, actor: int, siege_perk: bool = false) -> Dictionary:
	## Claims `coord` for `actor` and runs multi-wave chain-reaction cascade flips!
	if not cells.has(coord) or cells[coord] != Owner.NEUTRAL:
		return {"valid": false, "flipped": [], "waves": [], "was_boost": false, "cascade_depth": 0}

	var enemy := Owner.RIVAL if actor == Owner.PLAYER else Owner.PLAYER
	cells[coord] = actor
	var was_boost := bool(boosts.get(coord, false))
	if was_boost:
		boosts.erase(coord)

	var all_flipped: Array[Vector2i] = []
	var waves: Array = []
	var frontier: Array[Vector2i] = [coord]
	var wave_index := 0

	# Chain-reaction loop: Wave 0 triggers around the claimed hex; subsequent waves cascade from newly flipped hexes
	while not frontier.is_empty() and wave_index < 6:
		var next_flips: Array[Vector2i] = []
		var checked: Dictionary = {}

		for src in frontier:
			var is_shockwave := (wave_index == 0 and was_boost and src == coord)
			for n in neighbors(src):
				if checked.has(n) or cells[n] != enemy:
					continue
				checked[n] = true
				if is_shockwave:
					next_flips.append(n)
					continue
				var pressure := 0
				for nn in neighbors(n):
					if cells[nn] == actor:
						pressure += 1
				if pressure >= _pressure_needed(n, siege_perk):
					next_flips.append(n)

		if next_flips.is_empty():
			break

		for f in next_flips:
			cells[f] = actor
			fortified.erase(f)  # Cracked bastion loses enemy fortification
			all_flipped.append(f)

		waves.append(next_flips)
		frontier = next_flips
		wave_index += 1

	return {
		"valid": true,
		"flipped": all_flipped,
		"waves": waves,
		"was_boost": was_boost,
		"cascade_depth": waves.size(),
	}


func score_counts() -> Dictionary:
	var p := 0
	var r := 0
	var n := 0
	var playable := 0
	for v in cells.values():
		if v == Owner.WALL:
			continue
		playable += 1
		if v == Owner.PLAYER:
			p += 1
		elif v == Owner.RIVAL:
			r += 1
		else:
			n += 1
	return {"player": p, "rival": r, "neutral": n, "total": playable}


func choose_rival_move(rng: RandomNumberGenerator, personality: int = AIPersonality.FLANKER, player_siege_perk: bool = false) -> Vector2i:
	var moves := legal_moves(Owner.RIVAL)
	if moves.is_empty():
		return Vector2i(999, 999)

	var best_val := -9999.0
	var best_moves: Array[Vector2i] = []

	for m in moves:
		var sim := duplicate_grid()
		var res := sim.apply_move(m, Owner.RIVAL, false)
		var flipped_count: int = res.flipped.size()
		var val := 1.0 + float(flipped_count) * 4.5 + float(res.cascade_depth) * 1.5

		if res.was_boost:
			val += 5.0 if personality >= AIPersonality.FLANKER else 2.5
		if fortified.get(m, false):
			val += 3.5 if personality == AIPersonality.FORTRESS else 1.5
		if personality == AIPersonality.FORTRESS:
			val += float(sim.neighbors(m).size()) * 0.45

		# 2-ply tactical counter-threat evaluation for Fortress & Mastermind
		if personality >= AIPersonality.FORTRESS:
			var player_replies := sim.legal_moves(Owner.PLAYER)
			var worst_reply := 0.0
			for pm in player_replies:
				var pres := sim.preview_move(pm, Owner.PLAYER, player_siege_perk)
				var threat := float(pres.flipped.size()) * 4.0 + (4.5 if pres.was_boost else 0.0)
				if threat > worst_reply:
					worst_reply = threat
			var reply_weight := 0.85 if personality == AIPersonality.MASTERMIND else 0.45
			val -= worst_reply * reply_weight
		elif personality == AIPersonality.SCOUT:
			val += rng.randf_range(0.0, 2.2)

		if val > best_val + 0.01:
			best_val = val
			best_moves = [m]
		elif absf(val - best_val) <= 0.01:
			best_moves.append(m)

	return best_moves[rng.randi_range(0, best_moves.size() - 1)]


static func axial_to_pixel(coord: Vector2i, hex_size: float, origin: Vector2) -> Vector2:
	var x := hex_size * (sqrt(3.0) * float(coord.x) + sqrt(3.0) * 0.5 * float(coord.y))
	var y := hex_size * (1.5 * float(coord.y))
	return origin + Vector2(x, y)


static func pixel_to_axial(pos: Vector2, hex_size: float, origin: Vector2) -> Vector2i:
	var p := pos - origin
	var qf := (sqrt(3.0) / 3.0 * p.x - 1.0 / 3.0 * p.y) / hex_size
	var rf := (2.0 / 3.0 * p.y) / hex_size
	return _axial_round(qf, rf)


static func _axial_round(qf: float, rf: float) -> Vector2i:
	var sf := -qf - rf
	var q := roundi(qf)
	var r := roundi(rf)
	var s := roundi(sf)
	var q_diff := absf(float(q) - qf)
	var r_diff := absf(float(r) - rf)
	var s_diff := absf(float(s) - sf)
	if q_diff > r_diff and q_diff > s_diff:
		q = -r - s
	elif r_diff > s_diff:
		r = -q - s
	return Vector2i(q, r)
