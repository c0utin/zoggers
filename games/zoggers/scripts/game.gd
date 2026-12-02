extends Node2D
## Zoggers — Portrait, touch-first 2D arcade orb-catcher bound to res://lab/memory.json.

const PALETTE := [Color("#5eead4"), Color("#a78bfa"), Color("#fbbf24"), Color("#fb7185")]

var rng := RandomNumberGenerator.new()
var memory := LabGameMemory.new()
var run_state := LabRunState.new("zoggers")
var telemetry := LabTelemetryLog.new("zoggers")
var sfx: LabSfxSynth

var hud_title := "ZOGGERS"
var player_y := 720.0
var player_radius := 34.0
var max_misses := 3
var min_spawn_interval := 0.42

var orbs: Array[Dictionary] = []
var player_x := 240.0
var misses := 0
var spawn_clock := 0.0


func _ready() -> void:
	rng.randomize()
	memory.reload()
	var slug := memory.game_slug("zoggers")
	hud_title = memory.title("Zoggers").to_upper()
	player_y = memory.get_float("player_y", 720.0)
	player_radius = memory.get_float("player_radius", 34.0)
	max_misses = maxi(1, memory.get_int("max_misses", 3))
	min_spawn_interval = memory.get_float("min_spawn_interval", 0.42)
	run_state = LabRunState.new(slug)
	telemetry = LabTelemetryLog.new(slug)
	sfx = LabSfxSynth.new()
	add_child(sfx)
	player_x = get_viewport_rect().size.x * 0.5
	telemetry.record("session_init", memory.telemetry_context())
	_reset_game()


func _process(delta: float) -> void:
	if run_state.phase != LabRunState.Phase.PLAYING:
		return
	run_state.tick(delta)
	spawn_clock -= delta
	if spawn_clock <= 0.0:
		_spawn_orb()
		spawn_clock = maxf(min_spawn_interval, 1.0 - run_state.elapsed * 0.012)

	var screen := get_viewport_rect().size
	for i in range(orbs.size() - 1, -1, -1):
		var orb := orbs[i]
		orb.position.y += orb.speed * delta
		orbs[i] = orb
		if orb.position.y > screen.y + 32.0:
			orbs.remove_at(i)
			misses += 1
			run_state.reset_combo()
			sfx.play_rival()
			if misses >= max_misses:
				run_state.end_run()
				sfx.play_lose()
				telemetry.record("run_end", {"score": run_state.score, "best": run_state.best_score, "duration_sec": snappedf(run_state.elapsed, 0.1)})
	queue_redraw()


func _spawn_orb() -> void:
	var screen := get_viewport_rect().size
	orbs.append({
		"position": Vector2(rng.randf_range(40.0, screen.x - 40.0), -36.0),
		"speed": rng.randf_range(230.0, 320.0) + run_state.elapsed * 3.5,
		"color": PALETTE[rng.randi_range(0, PALETTE.size() - 1)],
	})


func _input(event: InputEvent) -> void:
	if event is InputEventScreenTouch and event.pressed:
		_handle_tap(event.position)
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		_handle_tap(event.position)
	elif event is InputEventMouseMotion and Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT):
		player_x = clampf(event.position.x, player_radius, get_viewport_rect().size.x - player_radius)
		queue_redraw()


func _handle_tap(position: Vector2) -> void:
	if run_state.phase == LabRunState.Phase.GAME_OVER:
		_reset_game()
		return
	player_x = clampf(position.x, player_radius, get_viewport_rect().size.x - player_radius)
	for i in range(orbs.size() - 1, -1, -1):
		var orb: Dictionary = orbs[i]
		if orb.position.distance_to(Vector2(player_x, player_y)) <= player_radius + 25.0:
			orbs.remove_at(i)
			var streak := run_state.increment_combo()
			run_state.add_score(1)
			sfx.play_claim(streak)
			break
	queue_redraw()


func _reset_game() -> void:
	orbs.clear()
	misses = 0
	spawn_clock = 0.0
	run_state.start_run()


func _draw() -> void:
	var screen := get_viewport_rect().size
	for i in range(24):
		var x := fposmod(i * 137.0 + 19.0, screen.x)
		var y := fposmod(i * 211.0 + 37.0, screen.y)
		draw_circle(Vector2(x, y), 1.3 if i % 3 == 0 else 0.8, Color(0.55, 0.69, 0.93, 0.22))

	draw_string(ThemeDB.fallback_font, Vector2(28, 58), hud_title, HORIZONTAL_ALIGNMENT_LEFT, -1, 20, Color("#8494b5"))
	draw_string(ThemeDB.fallback_font, Vector2(28, 116), str(run_state.score), HORIZONTAL_ALIGNMENT_LEFT, -1, 48, Color("#f8fafc"))
	draw_string(ThemeDB.fallback_font, Vector2(28, 140), "BEST %d" % run_state.best_score, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("#8494b5"))
	draw_string(ThemeDB.fallback_font, Vector2(screen.x - 128, 54), "MISSES", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("#8494b5"))
	for i in range(max_misses):
		draw_circle(Vector2(screen.x - 105 + i * 29, 88), 7, Color("#fb7185") if i < misses else Color("#26344e"))

	for orb in orbs:
		var color: Color = orb.color
		draw_circle(orb.position, 25, Color(color, 0.13))
		draw_circle(orb.position, 14, color)
		draw_circle(orb.position + Vector2(-4, -5), 4, Color(1, 1, 1, 0.65))

	draw_circle(Vector2(player_x, player_y), 52, Color("#5eead4", 0.1))
	draw_circle(Vector2(player_x, player_y), player_radius, Color("#5eead4"))
	draw_circle(Vector2(player_x, player_y), 23, Color("#102637"))
	draw_circle(Vector2(player_x, player_y), 7, Color("#5eead4"))
	draw_string(ThemeDB.fallback_font, Vector2(0, player_y + 77), "TAP TO CATCH", HORIZONTAL_ALIGNMENT_CENTER, screen.x, 13, Color("#8494b5"))

	if run_state.phase == LabRunState.Phase.GAME_OVER:
		draw_rect(Rect2(Vector2.ZERO, screen), Color(0.015, 0.025, 0.06, 0.78))
		draw_string(ThemeDB.fallback_font, Vector2(0, screen.y * 0.43), "NICE RUN", HORIZONTAL_ALIGNMENT_CENTER, screen.x, 34, Color("#f8fafc"))
		draw_string(ThemeDB.fallback_font, Vector2(0, screen.y * 0.49), "SCORE  %d   ·   BEST %d" % [run_state.score, run_state.best_score], HORIZONTAL_ALIGNMENT_CENTER, screen.x, 19, Color("#5eead4"))
		draw_string(ThemeDB.fallback_font, Vector2(0, screen.y * 0.56), "TAP TO PLAY AGAIN", HORIZONTAL_ALIGNMENT_CENTER, screen.x, 14, Color("#a9b6cf"))
