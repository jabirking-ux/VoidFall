extends CanvasLayer
## In-game Pause Menu for VOIDFALL (480x270).

const SETTINGS_SCENE := preload("res://scenes/ui/settings_menu.tscn")

@onready var _root: Control = $Root
@onready var _title_label: Label = %TitleLabel
@onready var _resume_btn: Button = %ResumeButton
@onready var _settings_btn: Button = %SettingsButton
@onready var _abandon_btn: Button = %AbandonButton

var _settings_overlay: Control = null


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
	_resume_btn.grab_focus()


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
	GameState.finish_run(false)
	SceneRouter.go_to("res://scenes/ui/results_screen.tscn")
