class_name LabRunState
extends RefCounted
## Reusable run lifecycle, score/combo/streak tracking, and local best + daily persistence.

enum Phase { READY, PLAYING, PAUSED, GAME_OVER }

signal phase_changed(new_phase: int)
signal score_changed(score: int, best_score: int)

var game_id: String = "game"
var phase: int = Phase.READY
var score: int = 0
var best_score: int = 0
var best_streak: int = 0
var daily_best: int = 0
var last_daily_key: String = ""
var combo: int = 0
var elapsed: float = 0.0
var _save_path: String = "user://lab_save.cfg"


func _init(p_game_id: String = "game") -> void:
	game_id = p_game_id
	_load_save()


static func today_date_key() -> String:
	var d := Time.get_date_dict_from_system(true)
	return "%04d-%02d-%02d" % [int(d.get("year", 2026)), int(d.get("month", 1)), int(d.get("day", 1))]


static func today_seed() -> int:
	var d := Time.get_date_dict_from_system(true)
	return int(d.get("year", 2026)) * 10000 + int(d.get("month", 1)) * 100 + int(d.get("day", 1))


func start_run() -> void:
	score = 0
	combo = 0
	elapsed = 0.0
	_set_phase(Phase.PLAYING)
	score_changed.emit(score, best_score)


func add_score(points: int) -> void:
	if phase != Phase.PLAYING:
		return
	score = maxi(0, score + points)
	if score > best_score:
		best_score = score
		_write_save()
	score_changed.emit(score, best_score)


func record_streak(streak_val: int) -> void:
	if streak_val > best_streak:
		best_streak = streak_val
		_write_save()


func record_daily_score(daily_key: String, run_score: int) -> void:
	if last_daily_key != daily_key:
		last_daily_key = daily_key
		daily_best = run_score
		_write_save()
	elif run_score > daily_best:
		daily_best = run_score
		_write_save()


func increment_combo() -> int:
	combo += 1
	return combo


func reset_combo() -> void:
	combo = 0


func set_paused(paused: bool) -> void:
	if phase == Phase.PLAYING and paused:
		_set_phase(Phase.PAUSED)
	elif phase == Phase.PAUSED and not paused:
		_set_phase(Phase.PLAYING)


func end_run() -> void:
	if score > best_score:
		best_score = score
		_write_save()
	_set_phase(Phase.GAME_OVER)


func tick(delta: float) -> void:
	if phase == Phase.PLAYING:
		elapsed += delta


func _set_phase(next_phase: int) -> void:
	if phase != next_phase:
		phase = next_phase
		phase_changed.emit(phase)


func _load_save() -> void:
	var cfg := ConfigFile.new()
	if cfg.load(_save_path) == OK:
		best_score = int(cfg.get_value(game_id, "best_score", 0))
		best_streak = int(cfg.get_value(game_id, "best_streak", 0))
		last_daily_key = str(cfg.get_value(game_id, "last_daily_key", ""))
		if last_daily_key == today_date_key():
			daily_best = int(cfg.get_value(game_id, "daily_best", 0))
		else:
			daily_best = 0


func _write_save() -> void:
	var cfg := ConfigFile.new()
	cfg.load(_save_path)
	cfg.set_value(game_id, "best_score", best_score)
	cfg.set_value(game_id, "best_streak", best_streak)
	cfg.set_value(game_id, "last_daily_key", last_daily_key)
	cfg.set_value(game_id, "daily_best", daily_best)
	cfg.save(_save_path)
