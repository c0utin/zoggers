extends Node2D

const PALETTE := [Color("#5eead4"), Color("#a78bfa"), Color("#fbbf24"), Color("#fb7185")]
const PLAYER_Y := 720.0
const PLAYER_RADIUS := 34.0

var rng := RandomNumberGenerator.new()
var orbs: Array[Dictionary] = []
var player_x := 240.0
var score := 0
var misses := 0
var spawn_clock := 0.0
var elapsed := 0.0
var game_over := false


func _ready() -> void:
	rng.randomize()
	player_x = get_viewport_rect().size.x * 0.5


func _process(delta: float) -> void:
	if game_over:
		return
	elapsed += delta
	spawn_clock -= delta
	if spawn_clock <= 0.0:
		_spawn_orb()
		spawn_clock = maxf(0.42, 1.0 - elapsed * 0.012)

	var screen := get_viewport_rect().size
	for i in range(orbs.size() - 1, -1, -1):
		var orb := orbs[i]
		orb.position.y += orb.speed * delta
		orbs[i] = orb
		if orb.position.y > screen.y + 32.0:
			orbs.remove_at(i)
			misses += 1
			if misses >= 3:
				game_over = true
	queue_redraw()


func _spawn_orb() -> void:
	var screen := get_viewport_rect().size
	orbs.append({
		"position": Vector2(rng.randf_range(40.0, screen.x - 40.0), -36.0),
		"speed": rng.randf_range(230.0, 320.0) + elapsed * 3.5,
		"color": PALETTE[rng.randi_range(0, PALETTE.size() - 1)],
	})


func _input(event: InputEvent) -> void:
	if event is InputEventScreenTouch and event.pressed:
		_handle_tap(event.position)
	elif event is InputEventMouseButton and event.pressed and event.button_index == MOUSE_BUTTON_LEFT:
		_handle_tap(event.position)
	elif event is InputEventMouseMotion and Input.is_mouse_button_pressed(MOUSE_BUTTON_LEFT):
		player_x = clampf(event.position.x, PLAYER_RADIUS, get_viewport_rect().size.x - PLAYER_RADIUS)
		queue_redraw()


func _handle_tap(position: Vector2) -> void:
	if game_over:
		_reset_game()
		return
	player_x = clampf(position.x, PLAYER_RADIUS, get_viewport_rect().size.x - PLAYER_RADIUS)
	for i in range(orbs.size() - 1, -1, -1):
		var orb: Dictionary = orbs[i]
		if orb.position.distance_to(Vector2(player_x, PLAYER_Y)) <= PLAYER_RADIUS + 25.0:
			orbs.remove_at(i)
			score += 1
			break
	queue_redraw()


func _reset_game() -> void:
	orbs.clear()
	score = 0
	misses = 0
	elapsed = 0.0
	spawn_clock = 0.0
	game_over = false


func _draw() -> void:
	var screen := get_viewport_rect().size
	for i in range(24):
		var x := fposmod(i * 137.0 + 19.0, screen.x)
		var y := fposmod(i * 211.0 + 37.0, screen.y)
		draw_circle(Vector2(x, y), 1.3 if i % 3 == 0 else 0.8, Color(0.55, 0.69, 0.93, 0.22))

	draw_string(ThemeDB.fallback_font, Vector2(28, 58), "ZOGGERS", HORIZONTAL_ALIGNMENT_LEFT, -1, 20, Color("#8494b5"))
	draw_string(ThemeDB.fallback_font, Vector2(28, 116), str(score), HORIZONTAL_ALIGNMENT_LEFT, -1, 48, Color("#f8fafc"))
	draw_string(ThemeDB.fallback_font, Vector2(screen.x - 128, 54), "MISSES", HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("#8494b5"))
	for i in range(3):
		draw_circle(Vector2(screen.x - 105 + i * 29, 88), 7, Color("#fb7185") if i < misses else Color("#26344e"))

	for orb in orbs:
		var color: Color = orb.color
		draw_circle(orb.position, 25, Color(color, 0.13))
		draw_circle(orb.position, 14, color)
		draw_circle(orb.position + Vector2(-4, -5), 4, Color(1, 1, 1, 0.65))

	draw_circle(Vector2(player_x, PLAYER_Y), 52, Color("#5eead4", 0.1))
	draw_circle(Vector2(player_x, PLAYER_Y), PLAYER_RADIUS, Color("#5eead4"))
	draw_circle(Vector2(player_x, PLAYER_Y), 23, Color("#102637"))
	draw_circle(Vector2(player_x, PLAYER_Y), 7, Color("#5eead4"))
	draw_string(ThemeDB.fallback_font, Vector2(0, PLAYER_Y + 77), "TAP TO CATCH", HORIZONTAL_ALIGNMENT_CENTER, screen.x, 13, Color("#8494b5"))

	if game_over:
		draw_rect(Rect2(Vector2.ZERO, screen), Color(0.015, 0.025, 0.06, 0.78))
		draw_string(ThemeDB.fallback_font, Vector2(0, screen.y * 0.43), "NICE RUN", HORIZONTAL_ALIGNMENT_CENTER, screen.x, 34, Color("#f8fafc"))
		draw_string(ThemeDB.fallback_font, Vector2(0, screen.y * 0.49), "SCORE  %d" % score, HORIZONTAL_ALIGNMENT_CENTER, screen.x, 19, Color("#5eead4"))
		draw_string(ThemeDB.fallback_font, Vector2(0, screen.y * 0.56), "TAP TO PLAY AGAIN", HORIZONTAL_ALIGNMENT_CENTER, screen.x, 14, Color("#a9b6cf"))
