class_name LabTelemetryLog
extends RefCounted
## Local-first structured JSONL event & error logger for QA and Learn stages.

var game_slug: String = "game"
var session_id: String = ""
var log_path: String = "user://telemetry.jsonl"
var enabled: bool = true


func _init(p_game_slug: String = "game") -> void:
	game_slug = p_game_slug
	session_id = "%s-%d" % [game_slug, Time.get_unix_time_from_system()]


func record(event_name: String, payload: Dictionary = {}) -> void:
	if not enabled:
		return
	var entry := {
		"ts": Time.get_datetime_string_from_system(true),
		"game": game_slug,
		"session": session_id,
		"event": event_name,
		"data": payload,
	}
	var line := JSON.stringify(entry)
	var file := FileAccess.open(log_path, FileAccess.READ_WRITE)
	if file == null:
		file = FileAccess.open(log_path, FileAccess.WRITE)
	if file != null:
		file.seek_end()
		file.store_line(line)
		file.close()


func record_error(code: String, message: String, context: Dictionary = {}) -> void:
	var data := context.duplicate()
	data["code"] = code
	data["message"] = message
	record("error", data)
