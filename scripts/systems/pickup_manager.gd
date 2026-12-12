class_name PickupManager
extends Node2D
## Object-pooled XP gem, health orb, and void shard pickup manager with magnetic pull.

const MAX_PICKUPS := 320

var player: PlayerController = null
var _pool: Array[Dictionary] = []
var _textures: Dictionary = {}


func _ready() -> void:
	_load_textures()
	for _i in range(MAX_PICKUPS):
		var sp := Sprite2D.new()
		sp.visible = false
		add_child(sp)
		_pool.append({
			"active": false,
			"type": "xp_blue",
			"value": 1,
			"pos": Vector2.ZERO,
			"magnetized": false,
			"speed": 0.0,
			"sprite": sp
		})


func _load_textures() -> void:
	var defs := {
		"xp_blue": ["res://assets/svg/effects/xp_gem_blue.svg", Color(0.298, 0.788, 0.941)],
		"xp_green": ["res://assets/svg/effects/xp_gem_green.svg", Color(0.392, 0.875, 0.420)],
		"xp_purple": ["res://assets/svg/effects/xp_gem_purple.svg", Color(0.616, 0.306, 0.867)],
		"health_orb": ["res://assets/svg/effects/health_orb.svg", Color(0.969, 0.145, 0.306)],
		"full_heal_boost": ["res://assets/svg/pickups/full_heal_boost.svg", Color(1.0, 0.85, 0.25)],
		"chest": ["res://assets/svg/pickups/treasure_chest.svg", Color(0.957, 0.769, 0.188)],
		"void_shard": ["res://assets/svg/effects/void_shard.svg", Color(0.957, 0.769, 0.188)],
		"ban_gem": ["res://assets/svg/pickups/ban_gem.svg", Color(0.075, 0.220, 0.620)]
	}
	for k in defs.keys():
		var path: String = defs[k][0]
		var col: Color = defs[k][1]
		if k == "ban_gem" and FileAccess.file_exists(path):
			var bytes := FileAccess.get_file_as_bytes(path)
			if not bytes.is_empty():
				var img := Image.new()
				if img.load_svg_from_buffer(bytes, 1.0) == OK:
					_textures[k] = ImageTexture.create_from_image(img)
					continue
		_textures[k] = SimBridge.load_texture_or_fallback(path, Vector2i(10, 10), col)


func spawn_pickup(pickup_type: String, pos: Vector2, value: int = 1) -> void:
	for item in _pool:
		if not bool(item["active"]):
			item["active"] = true
			item["type"] = pickup_type
			item["value"] = value
			item["pos"] = pos
			item["magnetized"] = false
			item["speed"] = 60.0
			var sp: Sprite2D = item["sprite"]
			sp.texture = _textures.get(pickup_type, _textures["xp_blue"])
			sp.position = pos
			sp.visible = true
			return


func count_active_pickups(pickup_type: String) -> int:
	var count := 0
	for item in _pool:
		if bool(item["active"]) and str(item["type"]) == pickup_type:
			count += 1
	return count


func magnetize_all() -> void:
	for item in _pool:
		if bool(item["active"]):
			item["magnetized"] = true
			item["speed"] = maxf(float(item["speed"]), 220.0)


func spawn_xp(pos: Vector2, xp_amount: int) -> void:
	var ptype := "xp_blue"
	if xp_amount >= 25:
		ptype = "xp_purple"
	elif xp_amount >= 5:
		ptype = "xp_green"
	spawn_pickup(ptype, pos, xp_amount)


func _physics_process(delta: float) -> void:
	if not GameState.is_run_active or player == null:
		return

	var ppos := player.global_position
	var pull_r2 := player.pickup_radius * player.pickup_radius
	var collect_r2 := 12.0 * 12.0

	for item in _pool:
		if not bool(item["active"]):
			continue
		var pos: Vector2 = item["pos"]
		var to_player := ppos - pos
		var d2 := to_player.length_squared()

		if d2 <= collect_r2:
			_collect(item)
			continue

		if not bool(item["magnetized"]) and d2 <= pull_r2:
			item["magnetized"] = true

		if bool(item["magnetized"]):
			var spd := float(item["speed"]) + 380.0 * delta
			item["speed"] = spd
			pos += to_player.normalized() * spd * delta
			item["pos"] = pos
			(item["sprite"] as Sprite2D).position = pos


func _collect(item: Dictionary) -> void:
	var ptype: String = item["type"]
	var val: int = item["value"]
	item["active"] = false
	(item["sprite"] as Sprite2D).visible = false

	match ptype:
		"health_orb":
			player.heal(float(val))
			AudioManager.play_sfx("xp_pickup")
		"full_heal_boost":
			player.heal(GameState.player_max_hp)
			AudioManager.play_sfx("xp_pickup")
		"chest":
			GameState.run_shards_earned += val
			player.heal(25.0)
			GameState.add_xp(150)
			for other in _pool:
				if bool(other["active"]) and str(other["type"]) == "xp":
					other["magnetized"] = true
			AudioManager.play_sfx("level_up")
		"void_shard":
			GameState.run_shards_earned += val
			AudioManager.play_sfx("xp_pickup")
		"ban_gem":
			_trigger_player_ban_screen()
		_:
			GameState.add_xp(val)
			AudioManager.play_sfx("xp_pickup")


func _trigger_player_ban_screen() -> void:
	GameState.boss_defeated.emit("H4CK3R: [BAN HAMMER] > /ban Player — REJOIN REQUIRED!")
	AudioManager.play_sfx("player_hurt")
	if player:
		player.trigger_screen_shake(14.0)
	var extra := {}
	if player and player.weapon_manager and player.weapon_manager.has_method("get_summary_data"):
		extra = player.weapon_manager.get_summary_data()
	GameState.finish_run(false, extra)
	var tree := get_tree()
	if tree == null:
		return
	tree.paused = true

	var layer := CanvasLayer.new()
	layer.layer = 120
	layer.process_mode = Node.PROCESS_MODE_ALWAYS
	tree.root.add_child(layer)

	var tex: Texture2D = null
	var svg_path := "res://assets/svg/ui/player_banned_screen.svg"
	if FileAccess.file_exists(svg_path):
		var bytes := FileAccess.get_file_as_bytes(svg_path)
		if not bytes.is_empty():
			var img := Image.new()
			if img.load_svg_from_buffer(bytes, 1.0) == OK:
				tex = ImageTexture.create_from_image(img)
	if tex == null:
		tex = SimBridge.load_texture_or_fallback(svg_path, Vector2i(1280, 720), Color(0.02, 0.03, 0.10))

	var bg := TextureRect.new()
	bg.texture = tex
	bg.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	bg.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	bg.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_COVERED
	bg.mouse_filter = Control.MOUSE_FILTER_STOP
	layer.add_child(bg)

	var vbox := VBoxContainer.new()
	vbox.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	vbox.offset_left = -360
	vbox.offset_right = 360
	vbox.offset_top = -30
	vbox.offset_bottom = 110
	vbox.alignment = BoxContainer.ALIGNMENT_CENTER
	vbox.add_theme_constant_override("separation", 8)
	layer.add_child(vbox)

	var title_lbl := Label.new()
	title_lbl.text = "BANNED"
	title_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	title_lbl.add_theme_font_size_override("font_size", 52)
	title_lbl.add_theme_color_override("font_color", Color(1.0, 0.145, 0.306))
	vbox.add_child(title_lbl)

	var cmd_lbl := Label.new()
	cmd_lbl.text = "H4CK3R: /ban Player --reason=\"TRAP_GEM_COLLECTED\""
	cmd_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	cmd_lbl.add_theme_font_size_override("font_size", 18)
	cmd_lbl.add_theme_color_override("font_color", Color(0.361, 0.541, 1.0))
	vbox.add_child(cmd_lbl)

	var sub_lbl := Label.new()
	sub_lbl.text = "CONNECTION TERMINATED. YOU MUST REJOIN."
	sub_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	sub_lbl.add_theme_font_size_override("font_size", 16)
	sub_lbl.add_theme_color_override("font_color", Color(0.624, 0.722, 1.0))
	vbox.add_child(sub_lbl)

	var btn := Button.new()
	btn.text = "REJOIN / RESTART"
	btn.custom_minimum_size = Vector2(240, 52)
	btn.set_anchors_and_offsets_preset(Control.PRESET_CENTER_BOTTOM)
	btn.offset_left = -120
	btn.offset_right = 120
	btn.offset_top = -110
	btn.offset_bottom = -58
	btn.process_mode = Node.PROCESS_MODE_ALWAYS
	btn.pressed.connect(func() -> void:
		layer.queue_free()
		tree.paused = false
		tree.reload_current_scene()
	)
	layer.add_child(btn)
	btn.grab_focus()
