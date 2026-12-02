class_name LabGameMemory
extends RefCounted
## Loads a game's canonical Central Memory (`res://lab/memory.json`) at runtime so
## gameplay constants, HUD identity, and telemetry stay bound to the single source of truth.

const DEFAULT_PATH := "res://lab/memory.json"

var data: Dictionary = {}
var loaded: bool = false
var source_path: String = DEFAULT_PATH


func _init(p_path: String = DEFAULT_PATH) -> void:
	source_path = p_path
	reload()


func reload() -> bool:
	loaded = false
	data = {}
	if not FileAccess.file_exists(source_path):
		return false
	var raw := FileAccess.get_file_as_string(source_path)
	if raw.is_empty():
		return false
	var parsed: Variant = JSON.parse_string(raw)
	if parsed is Dictionary:
		data = parsed
		loaded = true
		return true
	return false


func game_slug(fallback: String = "game") -> String:
	return str(data.get("game", fallback))


func title(fallback: String = "GAME") -> String:
	return str(data.get("title", fallback))


func genre(fallback: String = "Arcade") -> String:
	return str(data.get("genre", fallback))


func north_star() -> String:
	return str(data.get("north_star_objective", ""))


func unique_hook() -> String:
	return str(data.get("unique_hook", ""))


func runtime_config() -> Dictionary:
	var cfg: Variant = data.get("runtime_config", {})
	return cfg if cfg is Dictionary else {}


func get_int(key: String, fallback: int) -> int:
	var cfg := runtime_config()
	return int(cfg.get(key, fallback))


func get_float(key: String, fallback: float) -> float:
	var cfg := runtime_config()
	return float(cfg.get(key, fallback))


func get_str(key: String, fallback: String) -> String:
	var cfg := runtime_config()
	return str(cfg.get(key, fallback))


func telemetry_context() -> Dictionary:
	return {
		"game": game_slug(),
		"title": title(),
		"genre": genre(),
		"memory_loaded": loaded,
		"memory_updated_at": str(data.get("updated_at", "")),
		"schema_version": int(data.get("schema_version", 1)),
	}
