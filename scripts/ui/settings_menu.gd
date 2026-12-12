extends Control
## Settings Menu for VOIDFALL (480x270). Works standalone or as an overlay in PauseMenu.

signal closed()

var is_overlay: bool = false

@onready var _title_label: Label = %TitleLabel
@onready var _master_slider: HSlider = %MasterSlider
@onready var _master_val: Label = %MasterValue
@onready var _music_slider: HSlider = %MusicSlider
@onready var _music_val: Label = %MusicValue
@onready var _sfx_slider: HSlider = %SFXSlider
@onready var _sfx_val: Label = %SFXValue
@onready var _fullscreen_chk: CheckBox = %FullscreenCheck
@onready var _shake_chk: CheckBox = %ScreenShakeCheck
@onready var _dmg_num_chk: CheckBox = %DamageNumbersCheck
@onready var _back_btn: Button = %BackButton


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	theme = UITheme.get_theme()
	_title_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_LG)
	_title_label.add_theme_color_override("font_color", UITheme.color("ui_text_primary", Color("#f1ecf8")))

	_load_from_save()

	_master_slider.value_changed.connect(_on_volume_changed)
	_music_slider.value_changed.connect(_on_volume_changed)
	_sfx_slider.value_changed.connect(_on_volume_changed)
	_fullscreen_chk.toggled.connect(_on_fullscreen_toggled)
	_shake_chk.toggled.connect(_on_toggle_changed)
	_dmg_num_chk.toggled.connect(_on_toggle_changed)
	_back_btn.pressed.connect(_on_back_pressed)
	_setup_sound_test(_back_btn.get_parent())

	_master_slider.grab_focus()


func _unhandled_input(event: InputEvent) -> void:
	if not visible:
		return
	if event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		_on_back_pressed()


func _load_from_save() -> void:
	var s: Dictionary = SaveManager.data.get("settings", {})
	_master_slider.set_value_no_signal(float(s.get("master_volume", 0.85)))
	_music_slider.set_value_no_signal(float(s.get("music_volume", 0.65)))
	_sfx_slider.set_value_no_signal(float(s.get("sfx_volume", 0.85)))
	_fullscreen_chk.set_pressed_no_signal(bool(s.get("fullscreen", false)))
	_shake_chk.set_pressed_no_signal(bool(s.get("screen_shake", true)))
	_dmg_num_chk.set_pressed_no_signal(bool(s.get("damage_numbers", true)))
	_update_value_labels()


func _update_value_labels() -> void:
	_master_val.text = "%d%%" % int(round(_master_slider.value * 100.0))
	_music_val.text = "%d%%" % int(round(_music_slider.value * 100.0))
	_sfx_val.text = "%d%%" % int(round(_sfx_slider.value * 100.0))


func _save_settings() -> void:
	var s: Dictionary = SaveManager.data.get("settings", {})
	s["master_volume"] = snappedf(_master_slider.value, 0.01)
	s["music_volume"] = snappedf(_music_slider.value, 0.01)
	s["sfx_volume"] = snappedf(_sfx_slider.value, 0.01)
	s["fullscreen"] = _fullscreen_chk.button_pressed
	s["screen_shake"] = _shake_chk.button_pressed
	s["damage_numbers"] = _dmg_num_chk.button_pressed
	SaveManager.data["settings"] = s
	AudioManager.apply_settings()
	SaveManager.write_save()


func _on_volume_changed(_val: float) -> void:
	_update_value_labels()
	_save_settings()


func _on_fullscreen_toggled(pressed: bool) -> void:
	UITheme.play_click()
	if DisplayServer.get_name() != "headless":
		var mode := DisplayServer.WINDOW_MODE_FULLSCREEN if pressed else DisplayServer.WINDOW_MODE_WINDOWED
		DisplayServer.window_set_mode(mode)
	_save_settings()


func _on_toggle_changed(_pressed: bool) -> void:
	UITheme.play_click()
	_save_settings()


var _sound_test_input: LineEdit = null
var _sound_test_status: Label = null


func _setup_sound_test(parent: Control) -> void:
	var row := HBoxContainer.new()
	row.add_theme_constant_override("separation", 6)
	var lbl := Label.new()
	lbl.text = "Sound Test:"
	row.add_child(lbl)
	_sound_test_input = LineEdit.new()
	_sound_test_input.placeholder_text = "Code..."
	_sound_test_input.custom_minimum_size = Vector2(90, 0)
	row.add_child(_sound_test_input)
	var btn := Button.new()
	btn.text = "Play"
	btn.pressed.connect(_on_sound_test_play)
	row.add_child(btn)
	_sound_test_status = Label.new()
	_sound_test_status.text = ""
	row.add_child(_sound_test_status)
	parent.add_child(row)


func _is_kingdom_cleared_or_dev() -> bool:
	var cleared: Array = SaveManager.data.get("cleared_stages", [])
	if not cleared.has("the_kingdom") and not GameState.dev_unlocked:
		if _sound_test_status:
			_sound_test_status.text = "Beat The Kingdom first!"
		return false
	return true


func _launch_secret_majin_stage(stage_id: String) -> void:
	if not _is_kingdom_cleared_or_dev():
		return
	GameState.simulation_no_autospawn = true
	GameState.secret_boss_id = ""
	GameState.is_hacker_fight = false
	GameState.start_new_run(GameState.selected_character_id, stage_id)
	SceneRouter.go_to("res://scenes/main/arena_run.tscn")


func _on_sound_test_play() -> void:
	if _sound_test_input == null:
		return
	var code := _sound_test_input.text.strip_edges()
	var lower_code := code.to_lower()
	if code == "11 11":
		if not _is_kingdom_cleared_or_dev():
			return
		GameState.simulation_no_autospawn = true
		GameState.secret_boss_id = "h4ck3r"
		GameState.start_new_run(GameState.selected_character_id, "the_kingdom")
		SceneRouter.go_to("res://scenes/main/arena_run.tscn")
	elif code == "∞" or lower_code == "fun is infinite":
		_launch_secret_majin_stage("endless_majin")
	elif lower_code == "originx" or lower_code == "origin x":
		_launch_secret_majin_stage("origin_x")
	else:
		AudioManager.play_sfx("ui_click")
		if _sound_test_status:
			_sound_test_status.text = "OK"


func _on_back_pressed() -> void:
	UITheme.play_click()
	_save_settings()
	if is_overlay:
		closed.emit()
	else:
		SceneRouter.go_to("res://scenes/main/main_menu.tscn")
