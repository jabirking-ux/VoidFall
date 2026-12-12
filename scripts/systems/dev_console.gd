extends CanvasLayer
## Developer Debug Console (CTRL + ALT + D, password: "1472").

var _unlocked: bool = false
var _panel: PanelContainer
var _pass_box: VBoxContainer
var _pass_input: LineEdit
var _pass_err: Label
var _tools_box: VBoxContainer
var _world_select: OptionButton
var _boss_select: OptionButton
var _time_input: LineEdit
var _god_btn: Button
var _god_mode: bool = false


func _ready() -> void:
	layer = 95
	process_mode = Node.PROCESS_MODE_ALWAYS
	visible = false
	_build_ui()


func _unhandled_input(event: InputEvent) -> void:
	if event is InputEventKey and event.pressed and not event.echo:
		if event.keycode == KEY_D and event.ctrl_pressed and event.alt_pressed:
			_toggle()
			get_viewport().set_input_as_handled()


func _toggle() -> void:
	if not visible and GameState.is_run_active and GameState.selected_stage_id == "endless_majin":
		return
	visible = not visible
	if visible:
		get_tree().paused = true
		if not _unlocked and _pass_input:
			_pass_input.text = ""
			_pass_err.text = ""
			_pass_input.grab_focus()
	else:
		get_tree().paused = false


func _play_majin_dev_break() -> void:
	var tree := get_tree()
	if tree == null:
		return
	var frames: Array[Texture2D] = []
	for i in range(4):
		var path := "res://assets/svg/ui/dev_break_frame_%d.svg" % i
		if FileAccess.file_exists(path):
			var bytes := FileAccess.get_file_as_bytes(path)
			if not bytes.is_empty():
				var img := Image.new()
				if img.load_svg_from_buffer(bytes, 1.0) == OK:
					frames.append(ImageTexture.create_from_image(img))
	if frames.is_empty():
		return
	var layer := CanvasLayer.new()
	layer.layer = 110
	layer.process_mode = Node.PROCESS_MODE_ALWAYS
	tree.root.add_child(layer)
	var rect := TextureRect.new()
	rect.texture = frames[0]
	rect.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	rect.mouse_filter = Control.MOUSE_FILTER_STOP
	layer.add_child(rect)
	var tw := layer.create_tween()
	for i in range(1, frames.size()):
		tw.tween_interval(0.35)
		var f_tex := frames[i]
		tw.tween_callback(func() -> void:
			if is_instance_valid(rect):
				rect.texture = f_tex
		)
	tw.tween_interval(0.45)
	tw.tween_callback(layer.queue_free)


func _build_ui() -> void:
	var dim := ColorRect.new()
	dim.color = Color(0.02, 0.01, 0.05, 0.72)
	dim.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(dim)

	var center := CenterContainer.new()
	center.set_anchors_preset(Control.PRESET_FULL_RECT)
	add_child(center)

	_panel = PanelContainer.new()
	_panel.custom_minimum_size = Vector2(300, 180)
	_panel.theme = UITheme.get_theme()
	center.add_child(_panel)

	var root_vb := VBoxContainer.new()
	root_vb.add_theme_constant_override("separation", 6)
	_panel.add_child(root_vb)

	var hdr := HBoxContainer.new()
	root_vb.add_child(hdr)
	var title := Label.new()
	title.text = "DEV CONSOLE"
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	title.add_theme_color_override("font_color", Color("#f4c430"))
	hdr.add_child(title)
	var close_btn := Button.new()
	close_btn.text = "X"
	close_btn.pressed.connect(_toggle)
	hdr.add_child(close_btn)

	# Password gate
	_pass_box = VBoxContainer.new()
	_pass_box.add_theme_constant_override("separation", 4)
	root_vb.add_child(_pass_box)

	var plbl := Label.new()
	plbl.text = "Enter Developer Password:"
	_pass_box.add_child(plbl)

	_pass_input = LineEdit.new()
	_pass_input.secret = true
	_pass_input.placeholder_text = "Password..."
	_pass_input.text_submitted.connect(_on_password_submitted)
	_pass_box.add_child(_pass_input)

	_pass_err = Label.new()
	_pass_err.add_theme_color_override("font_color", Color("#f7254e"))
	_pass_box.add_child(_pass_err)

	var unlock_btn := Button.new()
	unlock_btn.text = "Unlock"
	unlock_btn.pressed.connect(func() -> void: _on_password_submitted(_pass_input.text))
	_pass_box.add_child(unlock_btn)

	# Dev tools
	_tools_box = VBoxContainer.new()
	_tools_box.visible = false
	_tools_box.add_theme_constant_override("separation", 5)
	root_vb.add_child(_tools_box)

	# World launcher
	var w_row := HBoxContainer.new()
	_tools_box.add_child(w_row)
	_world_select = OptionButton.new()
	_world_select.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for sid in ["forgotten_forest", "ancient_ruins", "volcanic_wasteland", "frozen_ruins", "corrupted_temple", "the_kingdom"]:
		_world_select.add_item(sid)
	w_row.add_child(_world_select)
	var launch_btn := Button.new()
	launch_btn.text = "Start World"
	launch_btn.pressed.connect(func() -> void: _on_start_world(false))
	w_row.add_child(launch_btn)
	var sim_btn := Button.new()
	sim_btn.text = "Sim (No Spawn)"
	sim_btn.pressed.connect(func() -> void: _on_start_world(true))
	w_row.add_child(sim_btn)

	# Time skip
	var t_row := HBoxContainer.new()
	_tools_box.add_child(t_row)
	for sec in [90, 180, 360, 595]:
		var tb := Button.new()
		tb.text = "%d:%02d" % [sec / 60, sec % 60]
		tb.pressed.connect(func() -> void: GameState.run_elapsed = float(sec))
		t_row.add_child(tb)
	_time_input = LineEdit.new()
	_time_input.placeholder_text = "sec"
	_time_input.custom_minimum_size = Vector2(44, 0)
	t_row.add_child(_time_input)
	var set_t := Button.new()
	set_t.text = "Set"
	set_t.pressed.connect(func() -> void:
		if _time_input.text.is_valid_float():
			GameState.run_elapsed = maxf(0.0, float(_time_input.text))
	)
	t_row.add_child(set_t)

	# Summon boss
	var b_row := HBoxContainer.new()
	_tools_box.add_child(b_row)
	_boss_select = OptionButton.new()
	_boss_select.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	for bid in ["void_harbinger", "thorn_warden", "rune_sovereign", "archon_of_ashes", "glacial_monarch", "crimson_seraph", "the_prince", "the_king", "h4ck3r"]:
		_boss_select.add_item(bid)
	b_row.add_child(_boss_select)
	var sum_btn := Button.new()
	sum_btn.text = "Summon Boss"
	sum_btn.pressed.connect(_on_summon_boss)
	b_row.add_child(sum_btn)

	var hack_chk := CheckBox.new()
	hack_chk.text = "Hacker Unlocked"
	hack_chk.button_pressed = GameState.dev_unlocked
	hack_chk.toggled.connect(func(p: bool) -> void: GameState.dev_unlocked = p)
	_tools_box.add_child(hack_chk)

	# Player cheats
	var p_row := HBoxContainer.new()
	_tools_box.add_child(p_row)
	var lvl_btn := Button.new()
	lvl_btn.text = "+1 Level"
	lvl_btn.pressed.connect(func() -> void:
		visible = false
		GameState.add_xp(GameState.next_xp_threshold)
	)
	p_row.add_child(lvl_btn)
	var heal_btn := Button.new()
	heal_btn.text = "Full Heal"
	heal_btn.pressed.connect(_on_full_heal)
	p_row.add_child(heal_btn)
	_god_btn = Button.new()
	_god_btn.text = "God: OFF"
	_god_btn.pressed.connect(_on_toggle_god)
	p_row.add_child(_god_btn)


func _on_password_submitted(txt: String) -> void:
	if txt.strip_edges() == "1472":
		_unlocked = true
		GameState.dev_unlocked = true
		_pass_box.visible = false
		_tools_box.visible = true
	else:
		_pass_err.text = "Invalid password."


func _on_start_world(no_autospawn: bool = false) -> void:
	var sid := _world_select.get_item_text(_world_select.selected)
	visible = false
	get_tree().paused = false
	GameState.simulation_no_autospawn = no_autospawn
	GameState.start_new_run(GameState.selected_character_id, sid)
	SceneRouter.go_to("res://scenes/main/arena_run.tscn")


func _on_summon_boss() -> void:
	var bid := _boss_select.get_item_text(_boss_select.selected)
	var arena := get_tree().current_scene
	if arena and arena.has_node("EnemyManager"):
		var em := arena.get_node("EnemyManager")
		if em.has_method("spawn_boss"):
			em.spawn_boss(bid, 1.0)


func _on_full_heal() -> void:
	var arena := get_tree().current_scene
	if arena and arena.has_node("Player"):
		var p := arena.get_node("Player")
		if p.has_method("heal"):
			p.heal(9999.0)


func _on_toggle_god() -> void:
	_god_mode = not _god_mode
	_god_btn.text = "God: ON" if _god_mode else "God: OFF"
	var arena := get_tree().current_scene
	if arena and arena.has_node("Player"):
		var p := arena.get_node("Player")
		if _god_mode:
			p.set("_invuln_timer", 999999.0)
		else:
			p.set("_invuln_timer", 0.0)
