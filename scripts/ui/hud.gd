extends CanvasLayer
## In-game HUD for VOIDFALL (480x270).

@onready var _root: Control = $Root
@onready var _xp_bar: ProgressBar = %XPBar
@onready var _level_label: Label = %LevelLabel
@onready var _hp_bar: ProgressBar = %HPBar
@onready var _hp_label: Label = %HPLabel
@onready var _ability_bar: ProgressBar = %AbilityBar
@onready var _ability_label: Label = %AbilityLabel
@onready var _timer_label: Label = %TimerLabel
@onready var _kills_label: Label = %KillsLabel
@onready var _shards_label: Label = %ShardsLabel
@onready var _weapon_slots: HBoxContainer = %WeaponSlots
@onready var _passive_slots: HBoxContainer = %PassiveSlots
@onready var _boss_panel: PanelContainer = %BossPanel
@onready var _boss_name_label: Label = %BossNameLabel
@onready var _boss_hp_bar: ProgressBar = %BossHPBar

var _hp_tween: Tween = null
var _xp_tween: Tween = null
var _level_tween: Tween = null
var _boss_hp_tween: Tween = null
var _boss_indicator: Polygon2D = null
var _toast_panel: PanelContainer = null
var _toast_label: Label = null
var _toast_tween: Tween = null
var _majin_bar_scale_x: float = 3.0


func _ready() -> void:
	_root.theme = UITheme.get_theme()
	_setup_bar_styles()
	_setup_toast_banner()

	_boss_panel.visible = false
	_level_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_hp_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_ability_label.add_theme_font_size_override("font_size", 6)
	_timer_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_LG)
	_kills_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_shards_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_shards_label.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
	_boss_name_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_boss_name_label.add_theme_color_override("font_color", UITheme.color("crimson_glow", Color("#ff8fa3")))

	GameState.hp_changed.connect(_on_hp_changed)
	GameState.xp_changed.connect(_on_xp_changed)
	GameState.level_up_triggered.connect(_on_level_up)
	GameState.boss_spawned.connect(_on_boss_spawned)
	GameState.boss_hp_changed.connect(_on_boss_hp_changed)
	GameState.boss_defeated.connect(_on_boss_defeated)
	GameState.ability_cooldown_changed.connect(_on_ability_cooldown_changed)
	GameState.inventory_changed.connect(_on_inventory_changed)

	_on_xp_changed(GameState.player_xp, GameState.next_xp_threshold, GameState.player_level)
	_on_ability_cooldown_changed(0.0, 1.0)
	_refresh_starting_weapon()
	_setup_boss_indicator()


func _process(_delta: float) -> void:
	_timer_label.text = UITheme.format_time(GameState.run_elapsed)
	_kills_label.text = "KILLS: %d" % GameState.run_kills
	_shards_label.text = "SHARDS: %d" % GameState.run_shards_earned
	if _boss_panel.visible and GameState.is_majin_stage():
		_boss_hp_bar.scale.x = _majin_bar_scale_x
	_update_boss_indicator()


func _setup_bar_styles() -> void:
	var bg_dark := UITheme.color("ui_bg_dark", Color("#0f0c1a"))
	var border := UITheme.color("ui_border", Color("#4a3b75"))

	_xp_bar.add_theme_stylebox_override("background", UITheme.make_panel_style(bg_dark, border, 1, 0, 0))
	_xp_bar.add_theme_stylebox_override("fill", UITheme.make_panel_style(UITheme.color("astral_bright", Color("#4cc9f0")), border, 0, 0, 0))

	_hp_bar.add_theme_stylebox_override("background", UITheme.make_panel_style(bg_dark, border, 1, 0, 0))
	_hp_bar.add_theme_stylebox_override("fill", UITheme.make_panel_style(UITheme.color("crimson_bright", Color("#f7254e")), border, 0, 0, 0))

	_ability_bar.add_theme_stylebox_override("background", UITheme.make_panel_style(bg_dark, border, 1, 0, 0))
	_ability_bar.add_theme_stylebox_override("fill", UITheme.make_panel_style(UITheme.color("void_bright", Color("#9d4edd")), border, 0, 0, 0))

	_boss_hp_bar.add_theme_stylebox_override("background", UITheme.make_panel_style(bg_dark, border, 1, 0, 0))
	_boss_hp_bar.add_theme_stylebox_override("fill", UITheme.make_panel_style(UITheme.color("crimson_mid", Color("#a41623")), border, 0, 0, 0))


func _tween_bar(bar: ProgressBar, target: float, duration: float, prev_tween: Tween) -> Tween:
	if prev_tween != null and prev_tween.is_valid():
		prev_tween.kill()
	var tw := create_tween()
	tw.set_trans(Tween.TRANS_QUAD).set_ease(Tween.EASE_OUT)
	tw.tween_property(bar, "value", target, duration)
	return tw


var _low_hp_vignette: ColorRect = null
var _low_hp_tween: Tween = null


func _on_hp_changed(current: float, max_hp: float) -> void:
	_hp_bar.max_value = maxf(1.0, max_hp)
	_hp_tween = _tween_bar(_hp_bar, clampf(current, 0.0, max_hp), 0.12, _hp_tween)
	_hp_label.text = "%d / %d" % [ceili(maxf(0.0, current)), ceili(max_hp)]
	if _low_hp_vignette == null:
		_low_hp_vignette = ColorRect.new()
		_low_hp_vignette.set_anchors_preset(Control.PRESET_FULL_RECT)
		_low_hp_vignette.mouse_filter = Control.MOUSE_FILTER_IGNORE
		_low_hp_vignette.color = Color(0.95, 0.08, 0.18, 0.0)
		var sh := Shader.new()
		sh.code = """
shader_type canvas_item;
void fragment() {
	vec2 uv = UV - vec2(0.5);
	float d = length(uv) * 1.414;
	float edge = smoothstep(0.45, 1.0, d);
	COLOR = vec4(COLOR.rgb, COLOR.a * edge);
}
"""
		var mat := ShaderMaterial.new()
		mat.shader = sh
		_low_hp_vignette.material = mat
		add_child(_low_hp_vignette)
		move_child(_low_hp_vignette, 0)
	if max_hp > 0.0 and (current / max_hp) < 0.30 and current > 0.0:
		_hp_bar.modulate = Color(1.0, 0.35, 0.35, 1.0)
		if _low_hp_tween == null or not _low_hp_tween.is_valid():
			_low_hp_tween = create_tween().set_loops()
			_low_hp_tween.tween_property(_low_hp_vignette, "color:a", 0.22, 0.45)
			_low_hp_tween.tween_property(_low_hp_vignette, "color:a", 0.06, 0.45)
	else:
		_hp_bar.modulate = Color.WHITE
		if _low_hp_tween != null and _low_hp_tween.is_valid():
			_low_hp_tween.kill()
		_low_hp_vignette.color.a = 0.0


func _on_xp_changed(xp: int, next_threshold: int, level: int) -> void:
	_xp_bar.max_value = maxf(1.0, float(next_threshold))
	_xp_tween = _tween_bar(_xp_bar, clampf(float(xp), 0.0, float(next_threshold)), 0.15, _xp_tween)
	_level_label.text = "LV %d" % level


func _on_level_up(new_level: int) -> void:
	_level_label.text = "LV %d" % new_level
	_level_label.modulate = UITheme.color("gold_bright", Color("#f4c430"))
	if _level_tween != null and _level_tween.is_valid():
		_level_tween.kill()
	_level_tween = create_tween()
	_level_tween.tween_property(_level_label, "modulate", Color.WHITE, 0.4)


func _on_boss_spawned(boss_name: String, max_hp: float) -> void:
	_boss_name_label.text = boss_name.to_upper()
	_boss_hp_bar.max_value = maxf(1.0, max_hp)
	_boss_hp_bar.value = max_hp
	_boss_panel.visible = true
	if GameState.is_majin_stage():
		_apply_majin_fake_hp_bar()
	_show_toast("BOSS APPROACHES: %s" % boss_name.to_upper(), UITheme.color("crimson_glow", Color("#ff8fa3")))


func _apply_majin_fake_hp_bar() -> void:
	# Fun is infinite: the bar always reads 100% and spills off the right edge of the screen.
	var label_name := "ORIGIN X MAJIN" if GameState.selected_stage_id == "origin_x" else "MAJIN SONIC"
	_boss_name_label.text = "%s  [HP: ∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞∞]" % label_name
	_boss_panel.clip_contents = false
	_boss_hp_bar.clip_contents = false
	_boss_hp_bar.pivot_offset = Vector2.ZERO
	_boss_hp_bar.max_value = 100.0
	_boss_hp_bar.value = 100.0
	_majin_bar_scale_x = randf_range(2.6, 3.4)
	_boss_hp_bar.scale.x = _majin_bar_scale_x
	_boss_hp_bar.set_deferred("scale", Vector2(_majin_bar_scale_x, 1.0))


func _on_boss_hp_changed(current: float, max_hp: float) -> void:
	if GameState.is_majin_stage():
		# Real HP is intentionally hidden; always show a full, overflowing bar.
		if _boss_hp_tween and _boss_hp_tween.is_valid():
			_boss_hp_tween.kill()
		_apply_majin_fake_hp_bar()
		return
	_boss_hp_bar.max_value = maxf(1.0, max_hp)
	_boss_hp_tween = _tween_bar(_boss_hp_bar, clampf(current, 0.0, max_hp), 0.12, _boss_hp_tween)


func _on_boss_defeated(_boss_name: String) -> void:
	if ":" in _boss_name:
		_add_chat_line(_boss_name)
		return
	_boss_panel.visible = false
	if _boss_indicator:
		_boss_indicator.visible = false
	_show_toast("BOSS VANQUISHED!", UITheme.color("gold_bright", Color("#f4c430")))


var _chat_box: VBoxContainer = null
var _chat_panel: PanelContainer = null


func _add_chat_line(msg: String) -> void:
	if _chat_panel == null:
		_chat_panel = PanelContainer.new()
		_chat_panel.anchor_left = 0.0
		_chat_panel.anchor_right = 0.0
		_chat_panel.anchor_top = 1.0
		_chat_panel.anchor_bottom = 1.0
		_chat_panel.offset_left = 10.0
		_chat_panel.offset_right = 270.0
		_chat_panel.offset_top = -95.0
		_chat_panel.offset_bottom = -12.0
		_chat_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
		UITheme.apply_liquid_glass(_chat_panel, Color(0.08, 0.06, 0.16, 0.65), Color(0.45, 0.80, 1.0, 0.50), 6)
		add_child(_chat_panel)
		_chat_box = VBoxContainer.new()
		_chat_box.add_theme_constant_override("separation", 2)
		_chat_panel.add_child(_chat_box)
	_chat_panel.visible = true
	var lbl := Label.new()
	lbl.text = msg
	lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	lbl.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	var col := Color("#f4c430") if msg.begins_with("THE ") else Color("#4cc9f0")
	if "BAN HAMMER" in msg:
		col = Color("#f7254e")
	lbl.add_theme_color_override("font_color", col)
	_chat_box.add_child(lbl)
	if _chat_box.get_child_count() > 4:
		var oldest := _chat_box.get_child(0)
		_chat_box.remove_child(oldest)
		oldest.queue_free()
	get_tree().create_timer(7.0).timeout.connect(func() -> void:
		if not is_instance_valid(self):
			return
		if is_instance_valid(lbl):
			if is_instance_valid(_chat_box) and lbl.get_parent() == _chat_box:
				_chat_box.remove_child(lbl)
			lbl.queue_free()
		if is_instance_valid(_chat_box) and _chat_box.get_child_count() == 0 and is_instance_valid(_chat_panel):
			_chat_panel.visible = false
	)


func _setup_boss_indicator() -> void:
	_boss_indicator = Polygon2D.new()
	_boss_indicator.polygon = PackedVector2Array([
		Vector2(7.0, 0.0),
		Vector2(-5.0, -5.0),
		Vector2(-2.0, 0.0),
		Vector2(-5.0, 5.0),
	])
	_boss_indicator.color = UITheme.color("gold_bright", Color("#f4c430"))
	_boss_indicator.visible = false
	_boss_indicator.z_index = 10
	_root.add_child(_boss_indicator)


func _update_boss_indicator() -> void:
	if not _boss_indicator:
		return
	if not _boss_panel.visible:
		_boss_indicator.visible = false
		return
	var boss := get_tree().get_first_node_in_group("bosses") as Node2D
	if not is_instance_valid(boss):
		_boss_indicator.visible = false
		return
	var cam := get_viewport().get_camera_2d()
	if not cam:
		_boss_indicator.visible = false
		return
	var viewport_size := Vector2(480.0, 270.0)
	var screen_pos: Vector2 = (boss.global_position - cam.get_screen_center_position()) * cam.zoom + viewport_size * 0.5
	if Rect2(Vector2.ZERO, viewport_size).has_point(screen_pos):
		_boss_indicator.visible = false
		return
	var center := viewport_size * 0.5
	var dir := (screen_pos - center).normalized()
	if dir.length_squared() < 0.0001:
		_boss_indicator.visible = false
		return
	var pad := 14.0
	var half_w := viewport_size.x * 0.5 - pad
	var half_h := viewport_size.y * 0.5 - pad
	var tx := half_w / absf(dir.x) if absf(dir.x) > 0.0001 else INF
	var ty := half_h / absf(dir.y) if absf(dir.y) > 0.0001 else INF
	var t := minf(tx, ty)
	_boss_indicator.position = center + dir * t
	_boss_indicator.rotation = dir.angle()
	_boss_indicator.visible = true


func _on_ability_cooldown_changed(remaining: float, total: float) -> void:
	var char_cfg: Dictionary = DataRegistry.characters.get(GameState.selected_character_id, {})
	var ability_name: String = char_cfg.get("active_ability", {}).get("name", "Ability")
	if remaining <= 0.01 or total <= 0.0:
		_ability_bar.max_value = 1.0
		_ability_bar.value = 1.0
		_ability_label.text = "[SPC] %s: READY" % ability_name
	else:
		_ability_bar.max_value = total
		_ability_bar.value = clampf(total - remaining, 0.0, total)
		_ability_label.text = "[SPC] %s: %.1fs" % [ability_name, remaining]


func _refresh_starting_weapon() -> void:
	var char_cfg: Dictionary = DataRegistry.characters.get(GameState.selected_character_id, {})
	var start_w: String = char_cfg.get("starting_weapon", "")
	if start_w != "":
		set_inventory([{"id": start_w, "level": 1}], [])


func _on_inventory_changed() -> void:
	if GameState.has_meta("weapons") or GameState.has_meta("passives"):
		set_inventory(GameState.get_meta("weapons", []), GameState.get_meta("passives", []))


func set_inventory(weapons: Array, passives: Array) -> void:
	_populate_slots(_weapon_slots, weapons, true)
	_populate_slots(_passive_slots, passives, false)


func _populate_slots(container: HBoxContainer, items: Array, is_weapon: bool) -> void:
	for child in container.get_children():
		child.queue_free()

	for entry in items:
		var item_id := ""
		var level := 1
		var evolved := false
		if entry is String:
			item_id = entry
		elif entry is Dictionary:
			item_id = str(entry.get("id", ""))
			level = int(entry.get("level", 1))
			evolved = bool(entry.get("evolved", false))

		var cfg: Dictionary = {}
		if is_weapon:
			cfg = DataRegistry.evolutions.get(item_id, DataRegistry.weapons.get(item_id, {}))
		else:
			cfg = DataRegistry.passives.get(item_id, {})

		var slot := PanelContainer.new()
		slot.custom_minimum_size = Vector2(16, 16)
		slot.mouse_filter = Control.MOUSE_FILTER_PASS
		slot.tooltip_text = "%s (LV %d)\n%s" % [str(cfg.get("name", item_id)), level, str(cfg.get("description", ""))]
		var border_col := UITheme.color("gold_bright", Color("#f4c430")) if evolved else UITheme.color("ui_border", Color("#4a3b75"))
		slot.add_theme_stylebox_override("panel", UITheme.make_panel_style(UITheme.color("ui_bg_dark", Color("#0f0c1a")), border_col, 1, 1, 1))

		var icon := TextureRect.new()
		icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
		icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
		icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
		icon.texture = UITheme.load_svg_texture(cfg.get("icon", ""))
		slot.add_child(icon)

		var lvl_lbl := Label.new()
		lvl_lbl.text = "E" if evolved else str(level)
		lvl_lbl.add_theme_font_size_override("font_size", 6)
		lvl_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		lvl_lbl.vertical_alignment = VERTICAL_ALIGNMENT_BOTTOM
		lvl_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
		if evolved:
			lvl_lbl.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
		slot.add_child(lvl_lbl)

		container.add_child(slot)


func _setup_toast_banner() -> void:
	_toast_panel = PanelContainer.new()
	_toast_panel.name = "ToastBanner"
	_toast_panel.visible = false
	_toast_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_toast_panel.anchor_left = 0.5
	_toast_panel.anchor_right = 0.5
	_toast_panel.anchor_top = 0.0
	_toast_panel.anchor_bottom = 0.0
	_toast_panel.offset_top = 18.0
	_toast_panel.grow_horizontal = Control.GROW_DIRECTION_BOTH
	_toast_panel.grow_vertical = Control.GROW_DIRECTION_END

	_toast_label = Label.new()
	_toast_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_toast_label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_toast_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_toast_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_MD)
	_toast_panel.add_child(_toast_label)

	_root.add_child(_toast_panel)


func _show_toast(text: String, accent: Color) -> void:
	if _toast_panel == null or _toast_label == null:
		return
	if _toast_tween != null and _toast_tween.is_valid():
		_toast_tween.kill()

	_toast_label.text = text
	_toast_label.add_theme_color_override("font_color", accent)
	UITheme.apply_liquid_glass(_toast_panel, Color(0.11, 0.08, 0.20, 0.62), accent, 6)
	_toast_panel.visible = true
	_toast_panel.modulate.a = 0.0
	_toast_panel.offset_top = 10.0

	_toast_tween = create_tween()
	_toast_tween.set_parallel(true)
	_toast_tween.tween_property(_toast_panel, "modulate:a", 1.0, 0.18).set_trans(Tween.TRANS_QUAD).set_ease(Tween.EASE_OUT)
	_toast_tween.tween_property(_toast_panel, "offset_top", 18.0, 0.22).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
	_toast_tween.set_parallel(false)
	_toast_tween.tween_interval(2.2)
	_toast_tween.tween_property(_toast_panel, "modulate:a", 0.0, 0.30).set_trans(Tween.TRANS_QUAD).set_ease(Tween.EASE_IN)
	_toast_tween.tween_callback(func() -> void:
		if is_instance_valid(_toast_panel):
			_toast_panel.visible = false
	)
