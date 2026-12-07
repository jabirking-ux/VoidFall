extends Node
## Clean scene router with fade transition overlay.

var _fade_layer: CanvasLayer
var _fade_rect: ColorRect
var _is_transitioning: bool = false


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	_fade_layer = CanvasLayer.new()
	_fade_layer.layer = 100
	add_child(_fade_layer)
	_fade_rect = ColorRect.new()
	_fade_rect.color = Color(0.043, 0.035, 0.078, 0.0)
	_fade_rect.set_anchors_preset(Control.PRESET_FULL_RECT)
	_fade_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_fade_layer.add_child(_fade_rect)


func go_to(scene_path: String) -> void:
	if _is_transitioning:
		return
	if DisplayServer.get_name() == "headless":
		get_tree().change_scene_to_file(scene_path)
		return
	_is_transitioning = true
	var tw := create_tween()
	tw.set_pause_mode(Tween.TWEEN_PAUSE_PROCESS)
	tw.tween_property(_fade_rect, "color:a", 1.0, 0.16)
	await tw.finished
	get_tree().paused = false
	get_tree().change_scene_to_file(scene_path)
	var tw_in := create_tween()
	tw_in.set_pause_mode(Tween.TWEEN_PAUSE_PROCESS)
	tw_in.tween_property(_fade_rect, "color:a", 0.0, 0.18)
	await tw_in.finished
	_is_transitioning = false
