class_name LabTouchInput
extends RefCounted
## Normalizes touch and left-mouse press/drag/release events for mobile + web parity.

signal pressed(pos: Vector2)
signal dragged(pos: Vector2, delta: Vector2)
signal released(pos: Vector2)

var is_down: bool = false
var last_pos: Vector2 = Vector2.ZERO
var _active_touch_index: int = -1


func feed(event: InputEvent) -> bool:
	if event is InputEventScreenTouch:
		if event.pressed and not is_down:
			is_down = true
			_active_touch_index = event.index
			last_pos = event.position
			pressed.emit(event.position)
			return true
		elif not event.pressed and is_down and event.index == _active_touch_index:
			is_down = false
			_active_touch_index = -1
			last_pos = event.position
			released.emit(event.position)
			return true
	elif event is InputEventScreenDrag and is_down and event.index == _active_touch_index:
		var d: Vector2 = event.position - last_pos
		last_pos = event.position
		dragged.emit(event.position, d)
		return true
	elif event is InputEventMouseButton and event.button_index == MOUSE_BUTTON_LEFT:
		if event.pressed and not is_down:
			is_down = true
			last_pos = event.position
			pressed.emit(event.position)
			return true
		elif not event.pressed and is_down:
			is_down = false
			last_pos = event.position
			released.emit(event.position)
			return true
	elif event is InputEventMouseMotion and is_down and _active_touch_index == -1:
		var d: Vector2 = event.position - last_pos
		last_pos = event.position
		dragged.emit(event.position, d)
		return true
	return false
