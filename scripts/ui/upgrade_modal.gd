extends CanvasLayer
## Level-Up Upgrade Selection Modal for VOIDFALL (480x270).

signal upgrade_selected(option: Dictionary)

@onready var _root: Control = $Root
@onready var _title_label: Label = %TitleLabel
@onready var _subtitle_label: Label = %SubtitleLabel
@onready var _cards_box: HBoxContainer = %CardsBox

var _current_options: Array = []


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_WHEN_PAUSED
	_root.theme = UITheme.get_theme()
	_title_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_LG)
	_title_label.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
	_subtitle_label.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	_subtitle_label.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
	visible = false


func show_options(options: Array) -> void:
	_current_options = options.duplicate()
	for child in _cards_box.get_children():
		_cards_box.remove_child(child)
		child.queue_free()

	if _current_options.is_empty():
		visible = false
		get_tree().paused = false
		return

	var buttons: Array[Button] = []
	var count := mini(3, _current_options.size())
	for i in range(count):
		var opt: Dictionary = _current_options[i]
		var card_btn := _create_card_button(opt, i)
		_cards_box.add_child(card_btn)
		buttons.append(card_btn)

	for i in range(buttons.size()):
		var prev_btn := buttons[(i - 1 + buttons.size()) % buttons.size()]
		var next_btn := buttons[(i + 1) % buttons.size()]
		buttons[i].focus_neighbor_left = buttons[i].get_path_to(prev_btn)
		buttons[i].focus_neighbor_right = buttons[i].get_path_to(next_btn)

	visible = true
	get_tree().paused = true
	if not buttons.is_empty():
		buttons[0].grab_focus()


func _create_card_button(opt: Dictionary, index: int) -> Button:
	var kind: String = str(opt.get("kind", opt.get("type", "weapon")))
	var is_evolution := (kind == "evolution" or bool(opt.get("is_evolution", false)))
	var rarity: String = "evolution" if is_evolution else str(opt.get("rarity", "common"))
	var border_col := UITheme.get_rarity_color(rarity)
	var bg_col := Color("#261b10") if is_evolution else UITheme.color("ui_bg_panel", Color("#1a152b"))
	var hover_bg := Color("#3a2814") if is_evolution else UITheme.color("void_dark", Color("#2c164d"))

	var btn := Button.new()
	btn.custom_minimum_size = Vector2(132, 162)
	btn.add_theme_stylebox_override("normal", UITheme.make_glass_style(Color(bg_col.r, bg_col.g, bg_col.b, 0.68), border_col, 6))
	UITheme.apply_liquid_glass(btn, Color(bg_col.r, bg_col.g, bg_col.b, 0.68), border_col, 6)
	btn.add_theme_stylebox_override("hover", UITheme.make_panel_style(hover_bg, border_col, 2, 6, 6))
	btn.add_theme_stylebox_override("focus", UITheme.make_panel_style(hover_bg, UITheme.color("gold_bright", Color("#f4c430")), 2, 6, 6))
	btn.pressed.connect(_on_card_pressed.bind(index))

	var vbox := VBoxContainer.new()
	vbox.set_anchors_preset(Control.PRESET_FULL_RECT)
	vbox.offset_left = 6
	vbox.offset_top = 6
	vbox.offset_right = -6
	vbox.offset_bottom = -6
	vbox.mouse_filter = Control.MOUSE_FILTER_IGNORE
	vbox.add_theme_constant_override("separation", 4)
	btn.add_child(vbox)

	var tag_lbl := Label.new()
	tag_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	tag_lbl.add_theme_font_size_override("font_size", 6)
	tag_lbl.add_theme_color_override("font_color", border_col)
	tag_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	var next_lvl := int(opt.get("next_level", opt.get("level", 1)))
	if is_evolution:
		tag_lbl.text = "EVOLUTION"
	elif opt.has("tag"):
		tag_lbl.text = str(opt["tag"]).to_upper()
	elif next_lvl <= 1:
		tag_lbl.text = "NEW %s" % kind.to_upper()
	else:
		tag_lbl.text = "LV %d -> %d" % [next_lvl - 1, next_lvl]
	vbox.add_child(tag_lbl)

	var icon := TextureRect.new()
	icon.custom_minimum_size = Vector2(28, 28)
	icon.size_flags_horizontal = Control.SIZE_SHRINK_CENTER
	icon.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	icon.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	icon.mouse_filter = Control.MOUSE_FILTER_IGNORE
	icon.texture = UITheme.load_svg_texture(str(opt.get("icon", "")))
	vbox.add_child(icon)

	var name_lbl := Label.new()
	name_lbl.text = str(opt.get("name", "Upgrade"))
	name_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	name_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	name_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	if is_evolution:
		name_lbl.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
	vbox.add_child(name_lbl)

	var desc_lbl := Label.new()
	var desc_txt := str(opt.get("description", ""))
	if not is_evolution and next_lvl > 1 and kind == "weapon":
		var wid := str(opt.get("id", ""))
		var changes := "+22% DMG, -8% CD, +10% Area"
		if wid == "orbiting_sigils" and next_lvl == 2:
			changes = "+2 Blades, " + changes
		elif next_lvl == 3 or next_lvl == 5:
			changes = "+1 Projectile, " + changes
		desc_txt = "%s\n[%s]" % [desc_txt, changes]
	desc_lbl.text = desc_txt
	desc_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	desc_lbl.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	desc_lbl.size_flags_vertical = Control.SIZE_EXPAND_FILL
	desc_lbl.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
	desc_lbl.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
	desc_lbl.mouse_filter = Control.MOUSE_FILTER_IGNORE
	vbox.add_child(desc_lbl)

	return btn


func _on_card_pressed(index: int) -> void:
	if index < 0 or index >= _current_options.size():
		return
	var chosen: Dictionary = _current_options[index]
	UITheme.play_click()
	visible = false
	get_tree().paused = false
	upgrade_selected.emit(chosen)
