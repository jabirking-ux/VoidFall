extends Control
## Main Menu for VOIDFALL (480x270).

@onready var _emblem: TextureRect = %Emblem
@onready var _title_label: Label = %TitleLabel
@onready var _subtitle_label: Label = %SubtitleLabel
@onready var _shards_icon: TextureRect = %ShardsIcon
@onready var _shards_label: Label = %ShardsLabel
@onready var _play_btn: Button = %PlayButton
@onready var _armory_btn: Button = %ArmoryButton
@onready var _settings_btn: Button = %SettingsButton
@onready var _quit_btn: Button = %QuitButton


func _ready() -> void:
	theme = UITheme.get_theme()
	UITheme.animate_corner_reveal(self)
	AudioManager.start_ambient_music()

	_title_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_TITLE)
	_title_label.add_theme_color_override("font_color", UITheme.color("ui_text_primary", Color("#f1ecf8")))
	_subtitle_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_subtitle_label.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
	_shards_label.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))

	var emblem_tex := UITheme.load_svg_texture("res://assets/svg/ui/title_emblem.svg")
	if emblem_tex != null:
		_emblem.texture = emblem_tex
	var shard_tex := UITheme.load_svg_texture("res://assets/svg/icons/void_shard.svg")
	if shard_tex != null:
		_shards_icon.texture = shard_tex
	else:
		_shards_icon.visible = false

	_refresh_shards()
	SaveManager.save_updated.connect(_refresh_shards)

	_play_btn.pressed.connect(_on_play_pressed)
	_armory_btn.pressed.connect(_on_armory_pressed)
	_settings_btn.pressed.connect(_on_settings_pressed)
	_quit_btn.pressed.connect(_on_quit_pressed)

	var save_btn := Button.new()
	save_btn.text = "Save Data (.json)"
	save_btn.custom_minimum_size = _settings_btn.custom_minimum_size
	var btn_parent := _settings_btn.get_parent()
	if btn_parent:
		btn_parent.add_child(save_btn)
		btn_parent.move_child(save_btn, _settings_btn.get_index() + 1)
	save_btn.pressed.connect(func() -> void:
		SaveManager.save_data()
		var f := FileAccess.open("user://voidfall_save.json", FileAccess.WRITE)
		if f:
			f.store_string(JSON.stringify(SaveManager.data, "\t"))
			f.close()
		save_btn.text = "Saved! (voidfall_save.json)"
		get_tree().create_timer(2.0).timeout.connect(func() -> void:
			if is_instance_valid(save_btn):
				save_btn.text = "Save Data (.json)"
		)
	)

	var load_btn := Button.new()
	load_btn.text = "Load Data (.json)"
	load_btn.custom_minimum_size = _settings_btn.custom_minimum_size
	if btn_parent:
		btn_parent.add_child(load_btn)
		btn_parent.move_child(load_btn, save_btn.get_index() + 1)
	load_btn.pressed.connect(func() -> void:
		if not FileAccess.file_exists("user://voidfall_save.json"):
			load_btn.text = "No .json found!"
		else:
			var f := FileAccess.open("user://voidfall_save.json", FileAccess.READ)
			var parsed: Variant = JSON.parse_string(f.get_as_text()) if f else null
			if f:
				f.close()
			if parsed is Dictionary:
				for k in (parsed as Dictionary).keys():
					SaveManager.data[k] = (parsed as Dictionary)[k]
				SaveManager.save_data()
				SaveManager.save_updated.emit()
				_refresh_shards()
				load_btn.text = "Loaded! (voidfall_save.json)"
			else:
				load_btn.text = "Invalid .json!"
		get_tree().create_timer(2.0).timeout.connect(func() -> void:
			if is_instance_valid(load_btn):
				load_btn.text = "Load Data (.json)"
		)
	)

	if OS.has_feature("web"):
		_quit_btn.visible = false

	_setup_focus_neighbors()
	_play_btn.grab_focus()


func _refresh_shards() -> void:
	_shards_label.text = "%d SHARDS" % SaveManager.get_shards()


func _setup_focus_neighbors() -> void:
	var visible_btns: Array[Button] = [_play_btn, _armory_btn, _settings_btn]
	if _quit_btn.visible:
		visible_btns.append(_quit_btn)
	for i in range(visible_btns.size()):
		var prev_btn := visible_btns[(i - 1 + visible_btns.size()) % visible_btns.size()]
		var next_btn := visible_btns[(i + 1) % visible_btns.size()]
		visible_btns[i].focus_neighbor_top = visible_btns[i].get_path_to(prev_btn)
		visible_btns[i].focus_neighbor_bottom = visible_btns[i].get_path_to(next_btn)


func _on_play_pressed() -> void:
	UITheme.play_click()
	SceneRouter.go_to("res://scenes/ui/character_select.tscn")


func _on_armory_pressed() -> void:
	UITheme.play_click()
	SceneRouter.go_to("res://scenes/ui/progression_menu.tscn")


func _on_settings_pressed() -> void:
	UITheme.play_click()
	SceneRouter.go_to("res://scenes/ui/settings_menu.tscn")


func _on_quit_pressed() -> void:
	UITheme.play_click()
	get_tree().quit()
