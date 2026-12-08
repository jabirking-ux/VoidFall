extends Control
## Run Results Screen for VOIDFALL (480x270).

@onready var _banner_label: Label = %BannerLabel
@onready var _context_label: Label = %ContextLabel
@onready var _stats_grid: VBoxContainer = %StatsList
@onready var _retry_btn: Button = %RetryButton
@onready var _menu_btn: Button = %MainMenuButton


func _ready() -> void:
	theme = UITheme.get_theme()
	UITheme.animate_corner_reveal(self)
	_banner_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_TITLE)
	_context_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_context_label.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))

	_populate_summary()

	_retry_btn.pressed.connect(_on_retry_pressed)
	_menu_btn.pressed.connect(_on_menu_pressed)
	_retry_btn.focus_neighbor_right = _retry_btn.get_path_to(_menu_btn)
	_menu_btn.focus_neighbor_left = _menu_btn.get_path_to(_retry_btn)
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
		["Enemies Slain", str(int(summary.get("kills", 0)))],
		["Level Reached", str(int(summary.get("level", 1)))],
		["Damage Dealt", str(int(round(float(summary.get("damage_dealt", 0.0)))))],
		["Void Shards Earned", "+%d" % int(summary.get("shards_earned", 0))]
	]

	for i in range(rows.size()):
		var hbox := HBoxContainer.new()
		var k_lbl := Label.new()
		k_lbl.text = rows[i][0]
		k_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		k_lbl.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
		var v_lbl := Label.new()
		v_lbl.text = rows[i][1]
		v_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		if i == rows.size() - 1:
			v_lbl.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
		hbox.add_child(k_lbl)
		hbox.add_child(v_lbl)
		_stats_grid.add_child(hbox)


func _on_retry_pressed() -> void:
	UITheme.play_click()
	GameState.start_new_run()
	SceneRouter.go_to("res://scenes/main/arena_run.tscn")


func _on_menu_pressed() -> void:
	UITheme.play_click()
	SceneRouter.go_to("res://scenes/main/main_menu.tscn")
