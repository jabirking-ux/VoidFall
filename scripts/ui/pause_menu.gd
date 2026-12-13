extends CanvasLayer
## In-game Pause Menu for VOIDFALL (480x270).

const SETTINGS_SCENE := preload("res://scenes/ui/settings_menu.tscn")

@onready var _root: Control = $Root
@onready var _title_label: Label = %TitleLabel
@onready var _resume_btn: Button = %ResumeButton
@onready var _settings_btn: Button = %SettingsButton
@onready var _abandon_btn: Button = %AbandonButton

var _settings_overlay: Control = null
var _build_row: HBoxContainer = null


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	_root.theme = UITheme.get_theme()
	_title_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_LG)
	_title_label.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))

	_resume_btn.pressed.connect(close_pause)
	_settings_btn.pressed.connect(_on_settings_pressed)
	_abandon_btn.pressed.connect(_on_abandon_pressed)

	_resume_btn.focus_neighbor_top = _resume_btn.get_path_to(_abandon_btn)
	_abandon_btn.focus_neighbor_bottom = _abandon_btn.get_path_to(_resume_btn)

	for btn in [_resume_btn, _settings_btn, _abandon_btn]:
		_bind_button_feedback(btn)

	_build_row = HBoxContainer.new()
	_build_row.alignment = BoxContainer.ALIGNMENT_CENTER
	_build_row.add_theme_constant_override("separation", 3)
	_title_label.get_parent().add_child(_build_row)
	_title_label.get_parent().move_child(_build_row, _title_label.get_index() + 1)

	visible = false


func _unhandled_input(event: InputEvent) -> void:
	if not GameState.is_run_active:
		return
	if _settings_overlay != null and is_instance_valid(_settings_overlay):
		return
	if event.is_action_pressed("pause_game"):
		get_viewport().set_input_as_handled()
		if visible:
			close_pause()
		elif not get_tree().paused:
			open_pause()


func open_pause() -> void:
	visible = true
	get_tree().paused = true
	UITheme.play_click()
	UITheme.animate_pop_in(_root)
	_refresh_build_row()
	_resume_btn.grab_focus()


func _refresh_build_row() -> void:
	if _build_row == null:
		return
	for ch in _build_row.get_children():
		_build_row.remove_child(ch)
		ch.queue_free()
	var items: Array = []
	items.append_array(GameState.get_meta("weapons", []))
	items.append_array(GameState.get_meta("passives", []))
	for entry in items:
		if not (entry is Dictionary):
			continue
		var item_id := str(entry.get("id", ""))
		var lvl := int(entry.get("level", 1))
		var cfg: Dictionary = DataRegistry.evolutions.get(item_id, DataRegistry.weapons.get(item_id, DataRegistry.passives.get(item_id, {})))
		var slot := PanelContainer.new()
		UITheme.apply_liquid_glass(slot, Color(0.10, 0.08, 0.18, 0.58), Color(0.65, 0.55, 0.95, 0.45), 6)
		slot.custom_minimum_size = Vector2(18, 18)
		slot.mouse_filter = Control.MOUSE_FILTER_PASS
		slot.tooltip_text = "%s (LV %d)\n%s" % [str(cfg.get("name", item_id)), lvl, str(cfg.get("description", ""))]
		var icon := TextureRect.new()
		icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
		icon.texture = SimBridge.load_texture_or_fallback(str(cfg.get("icon", "")), Vector2i(14, 14))
		slot.add_child(icon)
		_build_row.add_child(slot)


func close_pause() -> void:
	UITheme.play_click()
	visible = false
	get_tree().paused = false


func _on_settings_pressed() -> void:
	UITheme.play_click()
	if _settings_overlay != null and is_instance_valid(_settings_overlay):
		return
	_settings_overlay = SETTINGS_SCENE.instantiate()
	_settings_overlay.is_overlay = true
	_settings_overlay.closed.connect(_on_settings_closed)
	_root.add_child(_settings_overlay)


func _on_settings_closed() -> void:
	if _settings_overlay != null and is_instance_valid(_settings_overlay):
		_settings_overlay.queue_free()
	_settings_overlay = null
	_settings_btn.grab_focus()


func _on_abandon_pressed() -> void:
	UITheme.play_click()
	visible = false
	get_tree().paused = false
	GameState.finish_run(false)
	SceneRouter.go_to("res://scenes/ui/results_screen.tscn")


func _bind_button_feedback(btn: Button) -> void:
	btn.focus_entered.connect(func() -> void:
		if DisplayServer.get_name() == "headless":
			return
		if btn.has_meta("_scale_tween"):
			var prev_tw: Variant = btn.get_meta("_scale_tween", null)
			if prev_tw is Tween and (prev_tw as Tween).is_valid():
				(prev_tw as Tween).kill()
		btn.pivot_offset = btn.size * 0.5
		var tw := btn.create_tween()
		tw.set_pause_mode(Tween.TWEEN_PAUSE_PROCESS)
		tw.tween_property(btn, "scale", Vector2(1.04, 1.04), 0.1).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
		btn.set_meta("_scale_tween", tw)
	)
	btn.focus_exited.connect(func() -> void:
		if DisplayServer.get_name() == "headless":
			return
		if btn.has_meta("_scale_tween"):
			var prev_tw: Variant = btn.get_meta("_scale_tween", null)
			if prev_tw is Tween and (prev_tw as Tween).is_valid():
				(prev_tw as Tween).kill()
		btn.pivot_offset = btn.size * 0.5
		var tw := btn.create_tween()
		tw.set_pause_mode(Tween.TWEEN_PAUSE_PROCESS)
		tw.tween_property(btn, "scale", Vector2.ONE, 0.08).set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_OUT)
		btn.set_meta("_scale_tween", tw)
	)
