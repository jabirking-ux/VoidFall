extends Control
## Character & Stage Selection screen for VOIDFALL (480x270).

const CHARACTER_ORDER := ["vael", "lyra", "kael"]
const STAGE_ORDER := ["forgotten_forest", "ancient_ruins", "volcanic_wasteland"]

@onready var _shards_label: Label = %ShardsLabel
@onready var _back_btn: Button = %BackButton
@onready var _char_cards_box: HBoxContainer = %CharacterCardsBox
@onready var _char_name_label: Label = %CharNameLabel
@onready var _char_title_label: Label = %CharTitleLabel
@onready var _char_desc_label: Label = %CharDescLabel
@onready var _ability_label: Label = %AbilityLabel
@onready var _stats_label: Label = %StatsLabel
@onready var _unlock_btn: Button = %UnlockButton
@onready var _stage_list_box: VBoxContainer = %StageListBox
@onready var _stage_desc_label: Label = %StageDescLabel
@onready var _start_btn: Button = %StartRunButton

var _selected_char_id: String = "vael"
var _selected_stage_id: String = "forgotten_forest"
var _char_buttons: Dictionary = {}
var _stage_buttons: Dictionary = {}


func _ready() -> void:
	theme = UITheme.get_theme()
	UITheme.animate_corner_reveal(self)
	_selected_char_id = GameState.selected_character_id
	if not SaveManager.is_character_unlocked(_selected_char_id):
		_selected_char_id = "vael"
	_selected_stage_id = GameState.selected_stage_id
	if not SaveManager.is_stage_unlocked(_selected_stage_id):
		_selected_stage_id = "forgotten_forest"

	_shards_label.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
	_char_title_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_char_title_label.add_theme_color_override("font_color", UITheme.color("void_glow", Color("#e0aaff")))
	_char_desc_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_char_desc_label.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
	_ability_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_stats_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_stage_desc_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_stage_desc_label.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))

	_back_btn.pressed.connect(_on_back_pressed)
	_unlock_btn.pressed.connect(_on_unlock_pressed)
	_start_btn.pressed.connect(_on_start_pressed)
	for btn in [_back_btn, _unlock_btn, _start_btn]:
		_bind_focus_scale(btn)

	_build_character_cards()
	_build_stage_list()
	_refresh_all()

	if _char_buttons.has(_selected_char_id):
		(_char_buttons[_selected_char_id] as Button).grab_focus()


func _bind_focus_scale(btn: Button) -> void:
	if DisplayServer.get_name() == "headless":
		return
	btn.focus_entered.connect(func() -> void:
		btn.pivot_offset = btn.size * 0.5
		var tw := create_tween().set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
		tw.tween_property(btn, "scale", Vector2(1.04, 1.04), 0.12)
	)
	btn.focus_exited.connect(func() -> void:
		btn.pivot_offset = btn.size * 0.5
		var tw := create_tween().set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
		tw.tween_property(btn, "scale", Vector2.ONE, 0.1)
	)


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		_on_back_pressed()


func _build_character_cards() -> void:
	for child in _char_cards_box.get_children():
		child.queue_free()
	_char_buttons.clear()

	for cid in CHARACTER_ORDER:
		var cfg: Dictionary = DataRegistry.characters.get(cid, {})
		if cfg.is_empty():
			continue
		var btn := Button.new()
		btn.custom_minimum_size = Vector2(82, 74)
		btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		btn.pressed.connect(_on_character_selected.bind(cid))
		btn.focus_entered.connect(_on_character_selected.bind(cid))

		var vbox := VBoxContainer.new()
		vbox.set_anchors_preset(Control.PRESET_FULL_RECT)
		vbox.mouse_filter = Control.MOUSE_FILTER_IGNORE
		vbox.alignment = BoxContainer.ALIGNMENT_CENTER
		vbox.add_theme_constant_override("separation", 2)
		btn.add_child(vbox)

		var portrait := TextureRect.new()
		portrait.custom_minimum_size = Vector2(28, 28)
		portrait.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		portrait.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		portrait.mouse_filter = Control.MOUSE_FILTER_IGNORE
		var sprite_base: String = cfg.get("sprite_base", "")
		portrait.texture = UITheme.load_svg_texture(sprite_base + "_idle_0.svg")
		vbox.add_child(portrait)

		var name_lbl := Label.new()
		name_lbl.name = "NameLabel"
		name_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		name_lbl.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
		name_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
		var full_name: String = cfg.get("name", cid.capitalize())
		name_lbl.text = full_name.split(",")[0]
		vbox.add_child(name_lbl)

		var status_lbl := Label.new()
		status_lbl.name = "StatusLabel"
		status_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		status_lbl.add_theme_font_size_override("font_size", 6)
		status_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
		vbox.add_child(status_lbl)

		_char_cards_box.add_child(btn)
		_char_buttons[cid] = btn


func _build_stage_list() -> void:
	for child in _stage_list_box.get_children():
		child.queue_free()
	_stage_buttons.clear()

	for sid in STAGE_ORDER:
		var cfg: Dictionary = DataRegistry.stages.get(sid, {})
		if cfg.is_empty():
			continue
		var btn := Button.new()
		btn.custom_minimum_size = Vector2(0, 22)
		btn.alignment = HORIZONTAL_ALIGNMENT_LEFT
		btn.pressed.connect(_on_stage_selected.bind(sid))
		btn.focus_entered.connect(_on_stage_selected.bind(sid))
		_stage_list_box.add_child(btn)
		_stage_buttons[sid] = btn


func _refresh_all() -> void:
	_shards_label.text = "%d SHARDS" % SaveManager.get_shards()
	_refresh_character_cards()
	_refresh_character_details()
	_refresh_stages()
	_refresh_start_button()


func _refresh_character_cards() -> void:
	for cid in _char_buttons.keys():
		var btn: Button = _char_buttons[cid]
		var unlocked := SaveManager.is_character_unlocked(cid)
		var selected: bool = (str(cid) == _selected_char_id)
		var status_lbl: Label = btn.get_child(0).get_node("StatusLabel")
		var cfg: Dictionary = DataRegistry.characters.get(cid, {})
		if unlocked:
			status_lbl.text = cfg.get("title", "")
			status_lbl.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
		else:
			status_lbl.text = "LOCKED (%d)" % int(cfg.get("unlock_cost", 150))
			status_lbl.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))

		var border_col := UITheme.color("gold_bright", Color("#f4c430")) if selected else UITheme.color("ui_border", Color("#4a3b75"))
		var bg_col := UITheme.color("void_dark", Color("#2c164d")) if selected else UITheme.color("ui_bg_panel", Color("#1a152b"))
		btn.add_theme_stylebox_override("normal", UITheme.make_panel_style(bg_col, border_col, 1, 4, 4))


func _refresh_character_details() -> void:
	var cfg: Dictionary = DataRegistry.characters.get(_selected_char_id, {})
	if cfg.is_empty():
		return
	var unlocked := SaveManager.is_character_unlocked(_selected_char_id)
	_char_name_label.text = cfg.get("name", _selected_char_id)
	_char_title_label.text = cfg.get("title", "")
	_char_desc_label.text = cfg.get("description", "")

	var ability: Dictionary = cfg.get("active_ability", {})
	var weapon_id: String = cfg.get("starting_weapon", "")
	var weapon_name: String = DataRegistry.weapons.get(weapon_id, {}).get("name", weapon_id)
	_ability_label.text = "Weapon: %s\nAbility: %s (%.1fs CD) - %s" % [
		weapon_name,
		ability.get("name", ""),
		float(ability.get("cooldown", 0.0)),
		ability.get("description", "")
	]

	var stats: Dictionary = cfg.get("stats", {})
	_stats_label.text = "HP: %d  |  SPD: %d  |  ARM: %d  |  MIGHT: %d%%  |  CRIT: %d%%" % [
		int(stats.get("max_hp", 100)),
		int(stats.get("move_speed", 90)),
		int(stats.get("armor", 0)),
		int(round(float(stats.get("might", 1.0)) * 100.0)),
		int(round(float(stats.get("crit_chance", 0.05)) * 100.0))
	]

	if unlocked:
		_unlock_btn.visible = false
	else:
		var cost := int(cfg.get("unlock_cost", 150))
		_unlock_btn.visible = true
		_unlock_btn.text = "Unlock (%d Shards)" % cost
		_unlock_btn.disabled = SaveManager.get_shards() < cost


func _refresh_stages() -> void:
	for sid in _stage_buttons.keys():
		var btn: Button = _stage_buttons[sid]
		var cfg: Dictionary = DataRegistry.stages.get(sid, {})
		var unlocked := SaveManager.is_stage_unlocked(sid)
		var selected: bool = (str(sid) == _selected_stage_id)
		var prefix := "> " if selected else "  "
		if unlocked:
			btn.text = "%s%s" % [prefix, cfg.get("name", sid)]
		else:
			btn.text = "%s%s [LOCKED]" % [prefix, cfg.get("name", sid)]
		var border_col := UITheme.color("gold_bright", Color("#f4c430")) if selected else UITheme.color("ui_border", Color("#4a3b75"))
		var bg_col := UITheme.color("void_dark", Color("#2c164d")) if selected else UITheme.color("ui_bg_panel", Color("#1a152b"))
		btn.add_theme_stylebox_override("normal", UITheme.make_panel_style(bg_col, border_col, 1, 6, 3))

	var scfg: Dictionary = DataRegistry.stages.get(_selected_stage_id, {})
	if SaveManager.is_stage_unlocked(_selected_stage_id):
		var dur := UITheme.format_time(float(scfg.get("duration_sec", 600.0)))
		_stage_desc_label.text = "%s\nDuration: %s" % [scfg.get("description", ""), dur]
	else:
		_stage_desc_label.text = "%s\nUnlock: Complete a run in any stage." % scfg.get("description", "")


func _refresh_start_button() -> void:
	var can_start := (
		SaveManager.is_character_unlocked(_selected_char_id)
		and SaveManager.is_stage_unlocked(_selected_stage_id)
	)
	_start_btn.disabled = not can_start


func _on_character_selected(cid: String) -> void:
	if _selected_char_id != cid:
		UITheme.play_click()
	_selected_char_id = cid
	_refresh_character_cards()
	_refresh_character_details()
	_refresh_start_button()


func _on_stage_selected(sid: String) -> void:
	if _selected_stage_id != sid:
		UITheme.play_click()
	_selected_stage_id = sid
	_refresh_stages()
	_refresh_start_button()


func _on_unlock_pressed() -> void:
	var cfg: Dictionary = DataRegistry.characters.get(_selected_char_id, {})
	var cost := int(cfg.get("unlock_cost", 150))
	if SaveManager.unlock_character(_selected_char_id, cost):
		UITheme.play_click()
		_refresh_all()
		_start_btn.grab_focus()


func _on_start_pressed() -> void:
	if not SaveManager.is_character_unlocked(_selected_char_id) or not SaveManager.is_stage_unlocked(_selected_stage_id):
		return
	UITheme.play_click()
	GameState.start_new_run(_selected_char_id, _selected_stage_id)
	SceneRouter.go_to("res://scenes/main/arena_run.tscn")


func _on_back_pressed() -> void:
	UITheme.play_click()
	SceneRouter.go_to("res://scenes/main/main_menu.tscn")
