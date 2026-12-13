extends Control
## Run Results Screen for VOIDFALL (480x270).

@onready var _banner_label: Label = %BannerLabel
@onready var _context_label: Label = %ContextLabel
@onready var _stats_grid: VBoxContainer = %StatsList
@onready var _retry_btn: Button = %RetryButton
@onready var _menu_btn: Button = %MainMenuButton


func _ready() -> void:
	theme = UITheme.get_theme()
	var panel := get_node_or_null("CenterContainer/PanelContainer")
	if panel:
		UITheme.apply_liquid_glass(panel, Color(0.10, 0.08, 0.18, 0.65), Color(0.95, 0.77, 0.25, 0.55), 8)
	UITheme.animate_corner_reveal(self)
	_banner_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_TITLE)
	_context_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_context_label.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))

	_populate_summary()

	_retry_btn.pressed.connect(_on_retry_pressed)
	_menu_btn.pressed.connect(_on_menu_pressed)
	if GameState.is_majin_stage() and not bool(GameState.last_run_summary.get("victory", false)):
		_menu_btn.visible = false
		_menu_btn.disabled = true
	_retry_btn.focus_neighbor_right = _retry_btn.get_path_to(_menu_btn)
	_menu_btn.focus_neighbor_left = _menu_btn.get_path_to(_retry_btn)
	for btn in [_retry_btn, _menu_btn]:
		_bind_button_feedback(btn)
	_retry_btn.grab_focus()


func _populate_summary() -> void:
	var summary: Dictionary = GameState.last_run_summary
	var victory := bool(summary.get("victory", false))
	var char_id := str(summary.get("character_id", GameState.selected_character_id))
	var stage_id := str(summary.get("stage_id", GameState.selected_stage_id))
	var char_name: String = DataRegistry.characters.get(char_id, {}).get("name", char_id)
	var stage_name: String = DataRegistry.stages.get(stage_id, {}).get("name", stage_id)

	if victory:
		_banner_label.text = "VICTORY"
		_banner_label.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
	else:
		_banner_label.text = "DEFEAT"
		_banner_label.add_theme_color_override("font_color", UITheme.color("crimson_bright", Color("#f7254e")))

	_context_label.text = "%s  •  %s" % [char_name, stage_name]

	for child in _stats_grid.get_children():
		child.queue_free()

	var rows := [
		["Time Survived", UITheme.format_time(float(summary.get("elapsed", 0.0)))],
		["Enemies Slain", _format_int(int(summary.get("kills", 0)))],
		["Level Reached", str(int(summary.get("level", 1)))],
		["Damage Dealt", _format_int(int(round(float(summary.get("damage_dealt", 0.0)))))],
		["Void Shards Earned", "+%s" % _format_int(int(summary.get("shards_earned", 0)))]
	]

	UITheme.animate_pop_in(_banner_label, 0.04, 0.22)

	for i in range(rows.size()):
		var hbox := HBoxContainer.new()
		hbox.add_theme_constant_override("separation", 8)
		var k_lbl := Label.new()
		k_lbl.text = rows[i][0]
		k_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		k_lbl.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
		k_lbl.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
		var v_lbl := Label.new()
		v_lbl.text = rows[i][1]
		v_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		v_lbl.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
		if i == rows.size() - 1:
			v_lbl.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
		hbox.add_child(k_lbl)
		hbox.add_child(v_lbl)
		_stats_grid.add_child(hbox)
		UITheme.animate_pop_in(hbox, 0.06 + i * 0.04, 0.16)


func _on_retry_pressed() -> void:
	UITheme.play_click()
	GameState.start_new_run()
	SceneRouter.go_to("res://scenes/main/arena_run.tscn")


func _on_menu_pressed() -> void:
	UITheme.play_click()
	if GameState.selected_stage_id == "the_kingdom" and bool(GameState.last_run_summary.get("victory", false)):
		var overlay := ColorRect.new()
		overlay.color = Color(0.02, 0.02, 0.07, 0.0)
		overlay.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
		overlay.mouse_filter = Control.MOUSE_FILTER_STOP
		add_child(overlay)

		for offset in [Vector2(-4, -3), Vector2(4, 3), Vector2(-3, 4), Vector2(3, -4), Vector2.ZERO]:
			var inf := Label.new()
			inf.text = "∞"
			inf.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
			inf.offset_left = -120 + offset.x
			inf.offset_right = 120 + offset.x
			inf.offset_top = -90 + offset.y
			inf.offset_bottom = 90 + offset.y
			inf.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
			inf.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
			inf.add_theme_font_size_override("font_size", 140)
			var is_center: bool = (offset == Vector2.ZERO)
			inf.add_theme_color_override("font_color", Color(0.57, 0.53, 0.91, 0.32 if is_center else 0.14))
			overlay.add_child(inf)

		var tw := create_tween()
		tw.tween_property(overlay, "color:a", 0.96, 0.45)
		tw.tween_interval(1.1)
		tw.tween_callback(func() -> void:
			SceneRouter.go_to("res://scenes/main/main_menu.tscn")
		)
		return
	SceneRouter.go_to("res://scenes/main/main_menu.tscn")


func _format_int(value: int) -> String:
	var s := str(abs(value))
	var out := ""
	var count := 0
	for i in range(s.length() - 1, -1, -1):
		if count > 0 and count % 3 == 0:
			out = "," + out
		out = s[i] + out
		count += 1
	return ("-" + out) if value < 0 else out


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
		tw.tween_property(btn, "scale", Vector2.ONE, 0.08).set_trans(Tween.TRANS_SINE).set_ease(Tween.EASE_OUT)
		btn.set_meta("_scale_tween", tw)
	)
