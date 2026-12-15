class_name BossController
extends Node2D
## Boss & Mini-Boss controller with telegraphed attacks and multi-phase transitions.

signal boss_killed(boss_id: String, pos: Vector2, xp_value: int)

const ARENA_SIZE := 1600.0

@onready var sprite: Sprite2D = $Sprite2D

var sim_id: int = -1
var boss_id: String = "void_harbinger"
var boss_name: String = "Void Harbinger"
var max_hp: float = 850.0
var hp: float = 850.0
var speed: float = 54.0
var damage: float = 28.0
var armor: float = 4.0
var radius: float = 18.0
var xp_value: int = 50
var phase: int = 1
var is_dead: bool = false

var player: PlayerController = null
var enemy_manager: Node = null

var _attack_timer: float = 2.2
var _attack_pattern_idx: int = 0
var _active_telegraph: Dictionary = {} # {type, timer, max_timer, target_pos, points, radius}
var _dash_timer: float = 0.0
var _dash_vel: Vector2 = Vector2.ZERO
var _block_timer: float = 0.0
var _hit_flash_timer: float = 0.0
var _textures: Array[Texture2D] = []
var _texture_paths: Array[String] = []
var _anim_timer: float = 0.0
var _anim_frame: int = 0
var _troop_timer: float = 20.0
var _cached_svg_textures: Dictionary = {}
var _majin_clones: Array[Dictionary] = []
var _majin_afterimages: Array[Dictionary] = []
var _majin_rings: Array[Dictionary] = []
var _majin_fx_sprites: Array[Sprite2D] = []
var _majin_quote_layers: Array[CanvasLayer] = []
var _majin_note_beats_left: int = 0
var _majin_note_beat_idx: int = 0
var _majin_note_beat_timer: float = 0.0
var _majin_spiral_beats_left: int = 0
var _majin_spiral_beat_idx: int = 0
var _majin_spiral_beat_timer: float = 0.0


func _load_svg_texture(path: String, svg_scale: float = 0.5, fallback_col: Color = Color(0.459, 0.369, 0.769)) -> Texture2D:
	if _cached_svg_textures.has(path):
		return _cached_svg_textures[path] as Texture2D
	if FileAccess.file_exists(path):
		var bytes := FileAccess.get_file_as_bytes(path)
		if not bytes.is_empty():
			var img := Image.new()
			if img.load_svg_from_buffer(bytes, svg_scale) == OK:
				var tex := ImageTexture.create_from_image(img)
				tex.set_meta("svg_path", path)
				_cached_svg_textures[path] = tex
				return tex
	var fallback := SimBridge.load_texture_or_fallback(path, Vector2i(48, 48), fallback_col)
	if fallback != null:
		fallback.set_meta("svg_path", path)
	_cached_svg_textures[path] = fallback
	return fallback


func _is_majin_boss() -> bool:
	return boss_id == "majin_sonic"


func _uses_generic_phase2_minions() -> bool:
	return boss_id != "majin_sonic"


func _should_start_boss_ambient_music() -> bool:
	return boss_id != "majin_sonic"


func _get_base_sprite_scale() -> Vector2:
	return Vector2.ONE


func _get_base_sprite_modulate() -> Color:
	if boss_id == "majin_sonic":
		return Color.WHITE
	return Color(1.0, 0.25, 0.35, 1.0) if phase >= 3 else (Color(1.0, 0.65, 0.65, 1.0) if phase == 2 else Color.WHITE)


func _is_intro_locked() -> bool:
	return false


func _get_majin_clone_svg() -> String:
	return "res://assets/svg/enemies/majin_sonic_walk_0.svg"


func _get_majin_idle_svg() -> String:
	return "res://assets/svg/enemies/majin_sonic_idle_0.svg"


func _get_majin_choir_svg() -> String:
	return "res://assets/svg/enemies/majin_sonic_idle_0.svg"


func _get_majin_roll_svg() -> String:
	return "res://assets/svg/enemies/majin_sonic_roll.svg"


func _get_majin_clone_modulate() -> Color:
	return Color(0.65, 0.52, 1.0, 0.80)


func _get_majin_ring_color() -> Color:
	return Color(0.58, 0.44, 0.98, 0.85)


func _get_majin_clone_pop_ring_color() -> Color:
	return Color(0.62, 0.48, 1.0, 0.90)


func _get_majin_afterimage_modulate(prog: float) -> Color:
	return Color(0.55 + prog * 0.40, 0.42 + prog * 0.35, 1.0, 0.85)


func _get_majin_afterimage_draw_colors(prog: float) -> Array[Color]:
	return [
		Color(0.55, 0.42, 1.0, 0.14 + prog * 0.18),
		Color(0.70, 0.55, 1.0, 0.85)
	]


func _get_majin_telegraph_colors(progress: float) -> Array[Color]:
	return [
		Color(0.459, 0.369, 0.769, 0.18 + progress * 0.28),
		Color(0.68, 0.54, 1.0, 0.90)
	]


func _get_majin_quote_text(quote_key: String) -> String:
	match quote_key:
		"clones":
			return "MAJIN SONIC: FUN IS INFINITE!"
		"void":
			return "MAJIN SONIC: [ENDLESS_VOID] > NO_ESCAPE()"
		"chart":
			return "MAJIN SONIC: [ENDLESS_CHART] > ♪ ♫ ♪"
		"sega":
			return "MAJIN SONIC: ∞ SEGA ENTERPRISES ∞"
		_:
			return "MAJIN SONIC: FUN IS INFINITE!"


func _get_majin_quote_svg_path(quote_key: String) -> String:
	match quote_key:
		"clones":
			return "res://assets/svg/ui/majin_quote_fun_is_infinite.svg"
		"void":
			return "res://assets/svg/ui/majin_quote_endless_void.svg"
		"chart":
			return "res://assets/svg/ui/majin_quote_endless_chart.svg"
		"sega":
			return "res://assets/svg/ui/majin_quote_sega_enterprises.svg"
		_:
			return "res://assets/svg/ui/majin_quote_fun_is_infinite.svg"


func _load_boss_textures(sprite_base: String, fallback_col: Color) -> void:
	_textures.clear()
	_texture_paths.clear()
	for suffix in ["_idle_0.svg", "_walk_0.svg", "_walk_1.svg", "_walk_2.svg", "_walk_3.svg", "_walk_4.svg", "_walk_5.svg", "_walk_6.svg", "_walk_7.svg", "_attack_0.svg"]:
		var path: String = sprite_base + str(suffix)
		if FileAccess.file_exists(path) or ResourceLoader.exists(path):
			_textures.append(_load_svg_texture(path, 0.5, fallback_col))
			_texture_paths.append(path)
	if _textures.is_empty():
		var base_path := sprite_base + ".svg"
		_textures.append(_load_svg_texture(base_path, 0.5, fallback_col))
		_texture_paths.append(base_path)


func _on_boss_setup_complete() -> void:
	if boss_id == "h4ck3r":
		_spawn_ally_prince()
		_spawn_hacker_aura()


func setup(id: int, cfg: Dictionary, spawn_pos: Vector2, p_player: PlayerController, p_enemy_mgr: Node, hp_mult: float = 1.0) -> void:
	add_to_group("bosses")
	sim_id = id
	position = spawn_pos
	player = p_player
	enemy_manager = p_enemy_mgr
	if sprite == null:
		sprite = get_node_or_null("Sprite2D") as Sprite2D

	boss_id = str(cfg.get("id", "void_harbinger"))
	boss_name = str(cfg.get("name", "Void Harbinger"))
	max_hp = float(cfg.get("hp", 850.0)) * hp_mult * 1.25
	hp = max_hp
	speed = float(cfg.get("speed", 54.0)) * 1.08
	damage = float(cfg.get("damage", 28.0)) * 1.15
	armor = float(cfg.get("armor", 4.0))
	radius = float(cfg.get("radius", 18.0))
	xp_value = int(cfg.get("xp_value", 50))
	phase = 1
	is_dead = false
	_majin_spiral_beats_left = 0

	var sprite_base := str(cfg.get("sprite", "res://assets/svg/bosses/" + boss_id))
	if ResourceLoader.exists("res://assets/svg/bosses/" + boss_id + "_idle_0.svg"):
		sprite_base = "res://assets/svg/bosses/" + boss_id
	var fallback_col := Color(0.616, 0.306, 0.867) if boss_id == "void_harbinger" else Color(0.969, 0.145, 0.306)
	_load_boss_textures(sprite_base, fallback_col)

	if sprite:
		sprite.modulate = _get_base_sprite_modulate()
		sprite.scale = _get_base_sprite_scale()
		if not _textures.is_empty():
			sprite.texture = _textures[0]
	if _should_start_boss_ambient_music() and Engine.is_editor_hint() == false and has_node("/root/AudioManager"):
		get_node("/root/AudioManager").start_ambient_music("boss")

	AudioManager.play_sfx("boss_spawn")
	GameState.boss_spawned.emit(boss_name, max_hp)
	GameState.boss_hp_changed.emit(hp, max_hp)
	_on_boss_setup_complete()


var _hacker_regen_timer: float = 2.0


func _physics_process(delta: float) -> void:
	if is_dead or not GameState.is_run_active or player == null:
		return
	if boss_id == "h4ck3r" and hp > 0.0 and hp < max_hp:
		_hacker_regen_timer -= delta
		if _hacker_regen_timer <= 0.0:
			_hacker_regen_timer = 2.0
			var regen_amt := 4.0 if phase >= 3 else (1.5 if phase >= 2 else 0.5)
			hp = minf(max_hp, hp + regen_amt)
			GameState.boss_hp_changed.emit(hp, max_hp)
	if boss_id == "h4ck3r":
		_step_allies(delta)
		_step_hacker_aura(delta)
		_step_hacker_passives(delta)
	_step_majin_effects(delta)

	_update_visuals(delta)

	if _is_intro_locked():
		return

	if _block_timer > 0.0:
		_block_timer = maxf(0.0, _block_timer - delta)
		queue_redraw()

	if phase == 2 and _uses_generic_phase2_minions():
		_troop_timer -= delta
		if _troop_timer <= 0.0:
			_troop_timer = 20.0
			_summon_boss_troops(1)
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				var lead_pos := player.global_position + player.velocity * 0.35
				var aim := (lead_pos - position).normalized()
				var proj_svg := _get_boss_proj_svg()
				for offset_deg in [-14.0, 0.0, 14.0]:
					var dir := aim.rotated(deg_to_rad(offset_deg))
					enemy_manager.spawn_enemy_projectile(position, dir * 165.0, damage * 0.85, proj_svg)

	if _dash_timer > 0.0:
		_dash_timer = maxf(0.0, _dash_timer - delta)
		position += _dash_vel * delta
		_clamp_pos()
		if _dash_timer <= 0.0:
			_execute_slam_impact()
		return

	if not _active_telegraph.is_empty():
		_step_telegraph(delta)
		return

	# Chase player smoothly when not mid-telegraph
	var to_player := player.global_position - position
	var dist_sq := to_player.length_squared()
	if dist_sq > 1.0:
		var move_dir := to_player.normalized()
		if boss_id in ["the_prince", "the_king"]:
			var perp := Vector2(-move_dir.y, move_dir.x)
			var weave := sin(float(Time.get_ticks_msec()) * 0.0032) * 0.55
			move_dir = (move_dir + perp * weave).normalized()
			if dist_sq < 32400.0 and randf() < delta * 0.35:
				var side := 1.0 if randf() < 0.5 else -1.0
				_dash_timer = 0.16
				_dash_vel = perp * side * 340.0
		var p_mult := 1.15 if phase >= 3 else (1.18 if phase == 2 else 1.0)
		position += move_dir * speed * p_mult * delta
		_clamp_pos()
		if sprite:
			sprite.flip_h = move_dir.x < 0.0

	if position.distance_to(player.global_position) <= radius + 8.0:
		player.take_damage(damage)

	_attack_timer -= delta
	if _attack_timer <= 0.0 and _majin_note_beats_left <= 0 and _majin_spiral_beats_left <= 0:
		_start_next_telegraph()


func _clamp_pos() -> void:
	position.x = clampf(position.x, radius + 12.0, ARENA_SIZE - radius - 12.0)
	position.y = clampf(position.y, radius + 12.0, ARENA_SIZE - radius - 12.0)


func get_attack_patterns() -> Array[String]:
	var patterns: Array[String] = ["dash_slam", "radial_volley"]
	match boss_id:
		"thorn_warden":
			patterns = ["void_pillars", "radial_volley"]
		"rune_sovereign":
			patterns = ["radial_volley", "void_pillars"]
		"archon_of_ashes":
			patterns = ["dash_slam", "void_pillars", "radial_volley"]
		"glacial_monarch":
			patterns = ["radial_volley", "dash_slam"]
		"crimson_seraph":
			patterns = ["dash_slam", "radial_volley"]
		"the_prince":
			patterns = ["block", "charge", "royal_attack"]
		"the_king":
			patterns = ["spawn_mini_princes", "royal_attack", "dash_slam", "block"]
		"h4ck3r":
			if phase >= 3:
				patterns = ["kernel_panic", "alt_f4_fakeout", "firewall_breach", "ddos_flood", "sql_injection", "corrupt_blink", "glitch_teleport", "reverse_controls", "lag_spike", "spawn_ban_gems", "hack_barrage", "summon_all_kind"]
			else:
				patterns = ["reverse_controls", "lag_spike", "hitbox_desync", "memory_leak", "firewall_breach", "alt_f4_fakeout", "ddos_flood", "sql_injection", "spawn_ban_gems", "packet_loss", "corrupt_blink", "glitch_teleport", "hack_barrage", "summon_all_kind", "block"]
		"majin_sonic":
			patterns = ["infinite_clones", "musical_note_barrage", "fun_is_infinite_stare", "double_vision_swap", "sega_screen_flash", "sonic_cd_warp", "spin_roll", "encore_laser_cross", "eternal_laugh_ring", "clone_ambush_ring", "clone_choir_barrage", "mazin_mirror_wall", "endless_encore_swarm", "sega_cd_time_warp"]
			if phase >= 2:
				patterns.append_array(["double_clone_ambush", "rhythm_note_spiral", "sega_flash_double_ring"])
		_:
			if phase == 2:
				patterns.append("void_pillars")
	return patterns


func _start_next_telegraph() -> void:
	var patterns := get_attack_patterns()
	if patterns.is_empty():
		return
	var pattern: String = patterns[_attack_pattern_idx % patterns.size()]
	_attack_pattern_idx += 1
	_start_telegraph_for_pattern(pattern)


func _start_telegraph_for_pattern(pattern: String) -> void:
	match pattern:
		"dash_slam":
			var target := player.global_position
			_active_telegraph = {
				"type": "dash_slam",
				"timer": 0.80 if phase == 1 else 0.62,
				"max_timer": 0.80 if phase == 1 else 0.62,
				"target_pos": target,
				"radius": 38.0
			}
		"radial_volley":
			_active_telegraph = {
				"type": "radial_volley",
				"timer": 0.65,
				"max_timer": 0.65,
				"target_pos": position,
				"radius": 30.0
			}
		"void_pillars":
			var pts: Array[Vector2] = []
			var count := 4 if phase == 1 else 6
			for i in range(count):
				var offset := Vector2(randf_range(-85.0, 85.0), randf_range(-85.0, 85.0))
				if i == 0:
					offset = Vector2.ZERO
				var p := player.global_position + offset
				p.x = clampf(p.x, 32.0, ARENA_SIZE - 32.0)
				p.y = clampf(p.y, 32.0, ARENA_SIZE - 32.0)
				pts.append(p)
			_active_telegraph = {
				"type": "void_pillars",
				"timer": 0.95 if phase == 1 else 0.78,
				"max_timer": 0.95 if phase == 1 else 0.78,
				"points": pts,
				"radius": 28.0
			}
		"block":
			_block_timer = 2.0 if phase == 1 else 2.5
			_attack_timer = 0.85 if phase == 1 else 0.65
		"charge":
			var target := player.global_position + player.velocity * 0.25
			_active_telegraph = {
				"type": "charge",
				"timer": 0.45 if phase == 1 else 0.34,
				"max_timer": 0.45 if phase == 1 else 0.34,
				"target_pos": target,
				"radius": 34.0
			}
		"royal_attack":
			_active_telegraph = {
				"type": "royal_attack",
				"timer": 0.55 if phase == 1 else 0.42,
				"max_timer": 0.55 if phase == 1 else 0.42,
				"target_pos": player.global_position,
				"radius": 44.0
			}
		"spawn_mini_princes":
			_active_telegraph = {
				"type": "spawn_mini_princes",
				"timer": 0.75,
				"max_timer": 0.75,
				"target_pos": position,
				"radius": 42.0
			}
		"glitch_teleport":
			_active_telegraph = {
				"type": "glitch_teleport",
				"timer": 0.40,
				"max_timer": 0.40,
				"target_pos": player.global_position + Vector2.from_angle(randf() * TAU) * 85.0,
				"radius": 28.0
			}
		"hack_barrage":
			_active_telegraph = {
				"type": "hack_barrage",
				"timer": 0.50,
				"max_timer": 0.50,
				"target_pos": position,
				"radius": 46.0
			}
		"summon_all_kind":
			_active_telegraph = {
				"type": "summon_all_kind",
				"timer": 0.65,
				"max_timer": 0.65,
				"target_pos": position,
				"radius": 46.0
			}
		"lag_spike":
			_active_telegraph = {
				"type": "lag_spike",
				"timer": 0.45,
				"max_timer": 0.45,
				"target_pos": player.global_position,
				"radius": 52.0
			}
		"packet_loss":
			_active_telegraph = {
				"type": "packet_loss",
				"timer": 0.42,
				"max_timer": 0.42,
				"target_pos": position,
				"radius": 56.0
			}
		"reverse_controls":
			_active_telegraph = {
				"type": "reverse_controls",
				"timer": 0.45,
				"max_timer": 0.45,
				"target_pos": player.global_position,
				"radius": 44.0
			}
		"hitbox_desync":
			_active_telegraph = {
				"type": "hitbox_desync",
				"timer": 0.40,
				"max_timer": 0.40,
				"target_pos": position,
				"radius": 48.0
			}
		"memory_leak":
			_active_telegraph = {
				"type": "memory_leak",
				"timer": 0.50,
				"max_timer": 0.50,
				"target_pos": player.global_position,
				"radius": 52.0
			}
		"firewall_breach":
			_active_telegraph = {
				"type": "firewall_breach",
				"timer": 0.42,
				"max_timer": 0.42,
				"target_pos": player.global_position,
				"radius": 40.0
			}
		"alt_f4_fakeout":
			_active_telegraph = {
				"type": "alt_f4_fakeout",
				"timer": 0.55,
				"max_timer": 0.55,
				"target_pos": position,
				"radius": 60.0
			}
		"ddos_flood":
			_active_telegraph = {
				"type": "ddos_flood",
				"timer": 0.48,
				"max_timer": 0.48,
				"target_pos": position,
				"radius": 58.0
			}
		"sql_injection":
			_active_telegraph = {
				"type": "sql_injection",
				"timer": 0.40,
				"max_timer": 0.40,
				"target_pos": player.global_position,
				"radius": 38.0
			}
		"spawn_ban_gems":
			_active_telegraph = {
				"type": "spawn_ban_gems",
				"timer": 0.45,
				"max_timer": 0.45,
				"target_pos": position,
				"radius": 44.0
			}
		"kernel_panic":
			_active_telegraph = {
				"type": "kernel_panic",
				"timer": 0.42,
				"max_timer": 0.42,
				"target_pos": position,
				"radius": 72.0
			}
		"corrupt_blink":
			_active_telegraph = {
				"type": "corrupt_blink",
				"timer": 0.38,
				"max_timer": 0.38,
				"target_pos": player.global_position + Vector2.from_angle(randf() * TAU) * 95.0,
				"radius": 30.0
			}
		"infinite_clones":
			var clone_pts: Array[Vector2] = []
			var c_count := 8 if phase == 1 else 10
			for i in range(c_count):
				var ang := PI * 0.25 + (TAU / float(c_count)) * float(i)
				var p := player.global_position + Vector2.from_angle(ang) * 115.0
				p.x = clampf(p.x, 32.0, ARENA_SIZE - 32.0)
				p.y = clampf(p.y, 32.0, ARENA_SIZE - 32.0)
				clone_pts.append(p)
			_active_telegraph = {
				"type": "infinite_clones",
				"timer": 0.48 if phase == 1 else 0.36,
				"max_timer": 0.48 if phase == 1 else 0.36,
				"points": clone_pts,
				"radius": 24.0
			}
		"musical_note_barrage":
			_active_telegraph = {
				"type": "musical_note_barrage",
				"timer": 0.52 if phase == 1 else 0.40,
				"max_timer": 0.52 if phase == 1 else 0.40,
				"target_pos": position,
				"radius": 38.0
			}
		"fun_is_infinite_stare":
			_active_telegraph = {
				"type": "fun_is_infinite_stare",
				"timer": 0.68 if phase == 1 else 0.54,
				"max_timer": 0.68 if phase == 1 else 0.54,
				"target_pos": position,
				"radius": 64.0
			}
		"double_vision_swap":
			var offset := position - player.global_position
			var swap_dist := clampf(offset.length(), 95.0, 145.0)
			var opp_dir := (-offset.normalized()) if offset.length() > 8.0 else Vector2.from_angle(randf() * TAU)
			var opp_pos := player.global_position + opp_dir * swap_dist
			opp_pos.x = clampf(opp_pos.x, radius + 16.0, ARENA_SIZE - radius - 16.0)
			opp_pos.y = clampf(opp_pos.y, radius + 16.0, ARENA_SIZE - radius - 16.0)
			_active_telegraph = {
				"type": "double_vision_swap",
				"timer": 0.40 if phase == 1 else 0.30,
				"max_timer": 0.40 if phase == 1 else 0.30,
				"target_pos": opp_pos,
				"radius": 30.0
			}
		"sega_screen_flash":
			_active_telegraph = {
				"type": "sega_screen_flash",
				"timer": 0.50 if phase == 1 else 0.38,
				"max_timer": 0.50 if phase == 1 else 0.38,
				"target_pos": player.global_position,
				"radius": 64.0
			}
		"sonic_cd_warp":
			_active_telegraph = {
				"type": "sonic_cd_warp",
				"timer": 0.45 if phase == 1 else 0.34,
				"max_timer": 0.45 if phase == 1 else 0.34,
				"target_pos": position,
				"radius": 48.0
			}
		"spin_roll":
			_active_telegraph = {
				"type": "spin_roll",
				"timer": 0.42 if phase == 1 else 0.32,
				"max_timer": 0.42 if phase == 1 else 0.32,
				"target_pos": player.global_position,
				"radius": 38.0
			}
		"encore_laser_cross":
			_active_telegraph = {
				"type": "encore_laser_cross",
				"timer": 0.45 if phase == 1 else 0.35,
				"max_timer": 0.45 if phase == 1 else 0.35,
				"target_pos": position,
				"radius": 52.0
			}
		"eternal_laugh_ring":
			_active_telegraph = {
				"type": "eternal_laugh_ring",
				"timer": 0.40 if phase == 1 else 0.30,
				"max_timer": 0.40 if phase == 1 else 0.30,
				"target_pos": player.global_position,
				"radius": 56.0
			}
		"clone_ambush_ring":
			_active_telegraph = {
				"type": "clone_ambush_ring",
				"timer": 0.44 if phase == 1 else 0.34,
				"max_timer": 0.44 if phase == 1 else 0.34,
				"target_pos": player.global_position,
				"radius": 60.0
			}
		"clone_choir_barrage":
			_active_telegraph = {
				"type": "clone_choir_barrage",
				"timer": 0.42 if phase == 1 else 0.32,
				"max_timer": 0.42 if phase == 1 else 0.32,
				"target_pos": position,
				"radius": 46.0
			}
		"mazin_mirror_wall":
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_mirror_wall.svg", position + (player.global_position - position).normalized() * 48.0, 0.8, 1.8, 0.35)
			_active_telegraph = {
				"type": "mazin_mirror_wall",
				"timer": 0.44 if phase == 1 else 0.34,
				"max_timer": 0.44 if phase == 1 else 0.34,
				"target_pos": player.global_position,
				"radius": 52.0
			}
		"endless_encore_swarm":
			_active_telegraph = {
				"type": "endless_encore_swarm",
				"timer": 0.46 if phase == 1 else 0.34,
				"max_timer": 0.46 if phase == 1 else 0.34,
				"target_pos": player.global_position,
				"radius": 62.0
			}
		"sega_cd_time_warp":
			_active_telegraph = {
				"type": "sega_cd_time_warp",
				"timer": 0.45 if phase == 1 else 0.34,
				"max_timer": 0.45 if phase == 1 else 0.34,
				"target_pos": position,
				"radius": 56.0
			}
		"double_clone_ambush":
			var dbl_pts: Array[Vector2] = []
			for i in range(6):
				var p1 := player.global_position + Vector2.from_angle((TAU / 6.0) * float(i)) * 78.0
				p1.x = clampf(p1.x, 32.0, ARENA_SIZE - 32.0)
				p1.y = clampf(p1.y, 32.0, ARENA_SIZE - 32.0)
				dbl_pts.append(p1)
			for i in range(8):
				var p2 := player.global_position + Vector2.from_angle(PI / 8.0 + (TAU / 8.0) * float(i)) * 132.0
				p2.x = clampf(p2.x, 32.0, ARENA_SIZE - 32.0)
				p2.y = clampf(p2.y, 32.0, ARENA_SIZE - 32.0)
				dbl_pts.append(p2)
			_active_telegraph = {
				"type": "double_clone_ambush",
				"timer": 0.36,
				"max_timer": 0.36,
				"points": dbl_pts,
				"target_pos": player.global_position,
				"radius": 24.0
			}
		"rhythm_note_spiral":
			_active_telegraph = {
				"type": "rhythm_note_spiral",
				"timer": 0.36,
				"max_timer": 0.36,
				"target_pos": position,
				"radius": 44.0
			}
		"sega_flash_double_ring":
			_active_telegraph = {
				"type": "sega_flash_double_ring",
				"timer": 0.40,
				"max_timer": 0.40,
				"target_pos": player.global_position,
				"radius": 72.0
			}
	queue_redraw()


func _step_telegraph(delta: float) -> void:
	_active_telegraph["timer"] = float(_active_telegraph["timer"]) - delta
	queue_redraw()
	if float(_active_telegraph["timer"]) > 0.0:
		return

	var t_type: String = _active_telegraph["type"]
	var saved := _active_telegraph.duplicate(true)
	_active_telegraph.clear()
	queue_redraw()
	_execute_telegraph_pattern(t_type, saved)


func _execute_telegraph_pattern(t_type: String, saved: Dictionary) -> void:
	match t_type:
		"dash_slam":
			var target: Vector2 = saved["target_pos"]
			var dir := (target - position)
			var dist := dir.length()
			_dash_timer = 0.25
			_dash_vel = (dir.normalized() * minf(dist / 0.25, 340.0)) if dist > 1.0 else Vector2.ZERO
		"radial_volley":
			var count := 12 if phase == 1 else 18
			var base_ang := randf() * TAU
			for i in range(count):
				var ang := base_ang + float(i) * (TAU / float(count))
				var vel := Vector2(cos(ang), sin(ang)) * (135.0 if phase == 1 else 160.0)
				if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
					enemy_manager.spawn_enemy_projectile(position, vel, damage * 0.75)
			AudioManager.play_sfx("bolt")
			_attack_timer = 2.4 if phase == 1 else 1.7
		"void_pillars":
			var pts: Array = saved["points"]
			var rad: float = saved["radius"]
			for p in pts:
				if player.global_position.distance_to(p as Vector2) <= rad:
					player.take_damage(damage * 1.1)
			AudioManager.play_sfx("explosion")
			player.trigger_screen_shake(3.0)
			_attack_timer = 2.6 if phase == 1 else 1.85
		"charge":
			var target: Vector2 = saved["target_pos"]
			var dir := (target - position)
			var dist := dir.length()
			_dash_timer = 0.34
			_dash_vel = (dir.normalized() * minf(dist / 0.22, 760.0)) if dist > 1.0 else Vector2.ZERO
			if boss_id == "the_prince" and sprite and ResourceLoader.exists("res://assets/svg/bosses/the_prince_charge_0.svg"):
				sprite.texture = load("res://assets/svg/bosses/the_prince_charge_0.svg")
				if get_parent() != null and ResourceLoader.exists("res://assets/svg/effects/prince_charge_aura.svg"):
					var aura := Sprite2D.new()
					aura.texture = load("res://assets/svg/effects/prince_charge_aura.svg")
					aura.position = position
					aura.rotation = dir.angle()
					aura.scale = Vector2(1.8, 1.8)
					aura.z_index = 3
					get_parent().add_child(aura)
					var atw := aura.create_tween()
					atw.set_parallel(true)
					atw.tween_property(aura, "position", position + dir.normalized() * minf(dist, 160.0), 0.30)
					atw.tween_property(aura, "modulate:a", 0.0, 0.34)
					atw.chain().tween_callback(aura.queue_free)
			_attack_timer = (2.6 if phase == 1 else 1.85) * 0.95
		"royal_attack":
			var lead_pos := player.global_position + player.velocity * 0.28
			var aim := (lead_pos - position).normalized()
			var count := 5 if boss_id == "the_prince" else 9
			var spread := 50.0 if boss_id == "the_prince" else 88.0
			var proj_svg := _get_boss_proj_svg()
			for i in range(count):
				var t := (float(i) / float(maxi(1, count - 1))) - 0.5
				var dir := aim.rotated(deg_to_rad(t * spread))
				if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
					enemy_manager.spawn_enemy_projectile(position, dir * 185.0, damage * 0.9, proj_svg)
			if player.global_position.distance_to(position) <= radius + 36.0:
				player.take_damage(damage * 1.15)
			AudioManager.play_sfx("bolt")
			_attack_timer = 2.0 if phase == 1 else 1.45
		"spawn_mini_princes":
			_summon_boss_troops(2)
			AudioManager.play_sfx("boss_spawn")
			_attack_timer = 2.8 if phase == 1 else 2.2
		"glitch_teleport":
			var old_pos := position
			position = saved["target_pos"]
			_clamp_pos()
			if enemy_manager:
				var clone: Node = enemy_manager.spawn_enemy("mini_prince", old_pos, 1.0, 1.0)
				if clone != null:
					clone.hp = 10.0
					clone.max_hp = 10.0
			player.trigger_screen_shake(4.5)
			AudioManager.play_sfx("dash")
			_attack_timer = 0.75
		"hack_barrage":
			var aim := (player.global_position - position).normalized()
			var proj_svg := _get_boss_proj_svg()
			for i in range(12):
				var dir := aim.rotated((TAU / 12.0) * float(i))
				enemy_manager.spawn_enemy_projectile(position, dir * 185.0, damage * 0.60, proj_svg)
			AudioManager.play_sfx("bolt")
			_attack_timer = 1.65
		"summon_all_kind":
			if enemy_manager:
				var all_kinds := ["mini_prince", "castle_warrior", "castle_archer", "castle_deflector", "dread_knight", "void_mite", "shadow_stalker", "rift_spitter", "aegis_construct", "cult_acolyte", "volatile_husk"]
				var count := 12 if phase == 2 else 6
				var spd_mult := 0.70 if phase == 2 else 1.0
				for _i in range(count):
					var eid: String = all_kinds[randi() % all_kinds.size()]
					var offset := Vector2.from_angle(randf() * TAU) * randf_range(38.0, 68.0)
					enemy_manager.spawn_enemy(eid, position + offset, 1.0, spd_mult)
			AudioManager.play_sfx("boss_spawn")
			_attack_timer = 2.4
		"lag_spike":
			var proj_svg := _get_boss_proj_svg()
			for i in range(12):
				var dir := Vector2.from_angle((TAU / 12.0) * float(i))
				enemy_manager.spawn_enemy_projectile(position, dir * 210.0, damage * 0.80, proj_svg)
			var is_extreme := randf() < 0.30
			if is_extreme:
				GameState.boss_defeated.emit("H4CK3R: [CRITICAL LAG SPIKE DETECTED]")
			player.trigger_screen_shake(14.0 if is_extreme else 10.0)
			AudioManager.play_sfx("explosion")
			if DisplayServer.get_name() != "headless":
				var stutters := 36 if is_extreme else 22
				var freeze_dt := 0.22 if is_extreme else 0.12
				var freeze_scale := 0.005 if is_extreme else 0.02
				for _s in range(stutters):
					if is_dead or not is_inside_tree() or not GameState.is_run_active:
						Engine.time_scale = 1.0
						return
					if sprite:
						sprite.modulate = Color(0.2, 1.0, 0.9, 1.0) if _s % 2 == 0 else Color(1.0, 0.15, 0.55, 1.0)
						sprite.position = Vector2(randf_range(-10.0, 10.0), randf_range(-7.0, 7.0))
					Engine.time_scale = freeze_scale
					await get_tree().create_timer(freeze_dt, true, false, true).timeout
					Engine.time_scale = 1.0
					if is_dead or not is_inside_tree() or not GameState.is_run_active:
						return
					await get_tree().create_timer(0.08, true, false, true).timeout
					if is_dead or not is_inside_tree() or not GameState.is_run_active:
						return
				if sprite:
					sprite.modulate = Color.WHITE
					sprite.position = Vector2.ZERO
			_attack_timer = 1.35
		"packet_loss":
			var proj_svg := _get_boss_proj_svg()
			for i in range(16):
				var dir := Vector2.from_angle((TAU / 16.0) * float(i))
				enemy_manager.spawn_enemy_projectile(position, dir * (165.0 + float(i % 2) * 55.0), damage * 0.58, proj_svg)
			_summon_boss_troops(2)
			player.trigger_screen_shake(10.0)
			AudioManager.play_sfx("boss_spawn")
			_attack_timer = 1.5
		"reverse_controls":
			GameState.controls_reversed = true
			speed *= 0.5
			AudioManager.play_sfx("explosion")
			_attack_timer = 1.6
			get_tree().create_timer(2.2).timeout.connect(func() -> void:
				GameState.controls_reversed = false
				if not is_dead:
					speed *= 2.0
			)
		"hitbox_desync":
			GameState.boss_defeated.emit("H4CK3R: [DESYNC] > sprite_offset = ±18px")
			var proj_svg := _get_boss_proj_svg()
			for i in range(10):
				var dir := Vector2.from_angle((TAU / 10.0) * float(i))
				enemy_manager.spawn_enemy_projectile(position, dir * 175.0, damage * 0.60, proj_svg)
			if sprite:
				var dtw := sprite.create_tween()
				for _j in range(10):
					dtw.tween_property(sprite, "position", Vector2(randf_range(-18.0, 18.0), randf_range(-12.0, 12.0)), 0.08)
				dtw.tween_property(sprite, "position", Vector2.ZERO, 0.08)
			AudioManager.play_sfx("dash")
			_attack_timer = 1.3
		"memory_leak":
			GameState.boss_defeated.emit("H4CK3R: [ERR_MEMORY_LEAK] > allocating_hazards()")
			var proj_svg := _get_boss_proj_svg()
			for i in range(6):
				var ang := (TAU / 6.0) * float(i)
				var spawn_p := player.global_position + Vector2.from_angle(ang) * 90.0
				var inward := (player.global_position - spawn_p).normalized()
				enemy_manager.spawn_enemy_projectile(spawn_p, inward * 65.0, damage * 0.65, proj_svg)
			AudioManager.play_sfx("boss_spawn")
			_attack_timer = 1.6
		"firewall_breach":
			GameState.boss_defeated.emit("H4CK3R: [FIREWALL_BREACH] > bypassing_defenses()")
			var proj_svg := _get_boss_proj_svg()
			var aim := (player.global_position - position).normalized()
			for deg in [0.0, 90.0, 180.0, 270.0]:
				enemy_manager.spawn_enemy_projectile(position, aim.rotated(deg_to_rad(deg)) * 240.0, damage * 0.70, proj_svg)
			_dash_timer = 0.20
			_dash_vel = aim * 460.0
			AudioManager.play_sfx("dash")
			_attack_timer = 1.25
		"alt_f4_fakeout":
			GameState.boss_defeated.emit("H4CK3R: [ALT+F4] > terminating_player_process...")
			var proj_svg := _get_boss_proj_svg()
			for i in range(14):
				var dir := Vector2.from_angle((TAU / 14.0) * float(i))
				enemy_manager.spawn_enemy_projectile(position, dir * 190.0, damage * 0.62, proj_svg)
			if is_instance_valid(player):
				player.trigger_screen_shake(11.0)
			AudioManager.play_sfx("explosion")
			_attack_timer = 1.55
		"ddos_flood":
			GameState.boss_defeated.emit("H4CK3R: [DDOS_FLOOD] > flooding_arena_ports()")
			var proj_svg := _get_boss_proj_svg()
			for i in range(16):
				var dir := Vector2.from_angle((TAU / 16.0) * float(i))
				var spd := 175.0 if i % 2 == 0 else 230.0
				enemy_manager.spawn_enemy_projectile(position, dir * spd, damage * 0.60, proj_svg)
			AudioManager.play_sfx("explosion")
			_attack_timer = 1.35
		"sql_injection":
			GameState.boss_defeated.emit("H4CK3R: [SQL_INJECTION] > DROP TABLE player_hp;")
			var proj_svg := _get_boss_proj_svg()
			var aim := (player.global_position - position).normalized()
			for deg in [-16.0, -8.0, 0.0, 8.0, 16.0]:
				enemy_manager.spawn_enemy_projectile(position, aim.rotated(deg_to_rad(deg)) * 285.0, damage * 0.68, proj_svg)
			AudioManager.play_sfx("bolt")
			_attack_timer = 1.15
		"spawn_ban_gems":
			var pm: PickupManager = enemy_manager.pickup_manager if enemy_manager else null
			if pm:
				var active_gems := pm.count_active_pickups("ban_gem")
				var target_total := randi_range(3, 4)
				var to_spawn := maxi(0, target_total - active_gems)
				for _g in range(to_spawn):
					var offset := Vector2.from_angle(randf() * TAU) * randf_range(70.0, 175.0)
					var g_pos := player.global_position + offset
					g_pos.x = clampf(g_pos.x, 40.0, ARENA_SIZE - 40.0)
					g_pos.y = clampf(g_pos.y, 40.0, ARENA_SIZE - 40.0)
					pm.spawn_pickup("ban_gem", g_pos, 1)
				if to_spawn > 0:
					GameState.boss_defeated.emit("H4CK3R: [TRAP_DROP] > spawning_ban_gems()")
			AudioManager.play_sfx("boss_warn")
			_attack_timer = 1.30
		"kernel_panic":
			GameState.boss_defeated.emit("H4CK3R: [KERNEL_PANIC] > 0xDEAD_BEEF // DODGE_THIS")
			var proj_svg := _get_boss_proj_svg()
			for i in range(32):
				var dir := Vector2.from_angle((TAU / 32.0) * float(i))
				enemy_manager.spawn_enemy_projectile(position, dir * 250.0, damage * 0.85, proj_svg)
			var aim := (player.global_position - position).normalized()
			_dash_timer = 0.18
			_dash_vel = aim * 480.0
			if is_instance_valid(player):
				player.trigger_screen_shake(12.0)
			AudioManager.play_sfx("explosion")
			_attack_timer = 0.70
		"corrupt_blink":
			var proj_svg := _get_boss_proj_svg()
			for _b in range(3):
				position = player.global_position + Vector2.from_angle(randf() * TAU) * randf_range(75.0, 130.0)
				_clamp_pos()
				var aim := (player.global_position - position).normalized()
				for deg in [-18.0, 0.0, 18.0]:
					enemy_manager.spawn_enemy_projectile(position, aim.rotated(deg_to_rad(deg)) * 195.0, damage * 0.65, proj_svg)
			AudioManager.play_sfx("dash")
			_attack_timer = 1.2
		"infinite_clones":
			GameState.boss_defeated.emit(_get_majin_quote_text("clones"))
			_show_majin_quote_svg(_get_majin_quote_svg_path("clones"))
			var clone_svg := _get_majin_clone_svg()
			var clone_mod := _get_majin_clone_modulate()
			var clone_ring_col := _get_majin_ring_color()
			var clone_life := 1.45 if phase == 1 else 1.25
			var clone_spd := 120.0 if phase == 1 else 142.0
			var pts: Array = saved.get("points", [])
			for p in pts:
				_spawn_majin_clone(p as Vector2, clone_svg, clone_mod, clone_life, clone_spd, clone_ring_col)
			AudioManager.play_sfx("boss_spawn")
			_attack_timer = 2.3 if phase == 1 else 1.75
		"musical_note_barrage":
			GameState.boss_defeated.emit(_get_majin_quote_text("chart"))
			_show_majin_quote_svg(_get_majin_quote_svg_path("chart"))
			_fire_majin_note_beat(0)
			_majin_note_beats_left = 3
			_majin_note_beat_idx = 1
			_majin_note_beat_timer = 0.22 if phase == 1 else 0.17
			_attack_timer = 2.3 if phase == 1 else 1.75
		"fun_is_infinite_stare":
			GameState.boss_defeated.emit(_get_majin_quote_text("sega"))
			_show_majin_quote_svg(_get_majin_quote_svg_path("sega"))
			if is_instance_valid(player):
				player.trigger_screen_shake(9.5, 0.30)
				if player.global_position.distance_to(position) <= 68.0:
					player.take_damage(damage * 0.85)
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				var base_ang := (player.global_position - position).angle() if is_instance_valid(player) else 0.0
				var spd := 175.0 if phase == 1 else 205.0
				for i in range(12):
					var ang := base_ang + (TAU / 12.0) * float(i)
					enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang) * spd, damage * 0.72, "res://assets/svg/projectiles/majin_stare_orb.svg")
			_spawn_lavender_shockwave(position, 88.0, "res://assets/svg/effects/majin_infinite_shockwave.svg", 3.8)
			if sprite and is_inside_tree():
				var stw := sprite.create_tween()
				sprite.scale = Vector2(1.32, 1.32)
				stw.tween_property(sprite, "scale", _get_base_sprite_scale(), 0.26).set_ease(Tween.EASE_OUT)
			AudioManager.play_sfx("explosion")
			_attack_timer = 2.2 if phase == 1 else 1.65
		"double_vision_swap":
			var old_pos := position
			position = saved["target_pos"]
			_clamp_pos()
			if sprite and is_instance_valid(player):
				sprite.flip_h = (player.global_position.x - position.x) < 0.0
			var grin_tex := _load_svg_texture(_get_majin_idle_svg(), 0.5, Color(0.459, 0.369, 0.769))
			var after_sp: Sprite2D = null
			if get_parent() != null:
				after_sp = Sprite2D.new()
				after_sp.texture = grin_tex
				after_sp.position = old_pos
				after_sp.flip_h = sprite.flip_h if sprite else false
				after_sp.modulate = _get_majin_afterimage_modulate(0.0)
				after_sp.z_index = 4
				get_parent().add_child(after_sp)
			_majin_afterimages.append({
				"pos": old_pos,
				"timer": 0.7,
				"max_timer": 0.7,
				"sprite": after_sp
			})
			_majin_rings.append({
				"pos": position,
				"radius": 6.0,
				"max_radius": 36.0,
				"life": 0.26,
				"max_life": 0.26,
				"color": _get_majin_ring_color()
			})
			AudioManager.play_sfx("dash")
			_attack_timer = 1.9 if phase == 1 else 1.45
		"sega_screen_flash":
			GameState.boss_defeated.emit(_get_majin_quote_text("void"))
			_show_majin_quote_svg(_get_majin_quote_svg_path("void"))
			var center_p: Vector2 = saved.get("target_pos", player.global_position if is_instance_valid(player) else position)
			if get_parent() != null:
				var fx := Sprite2D.new()
				fx.texture = _load_svg_texture("res://assets/svg/effects/majin_sega_flash.svg", 1.0, Color(0.459, 0.369, 0.769))
				fx.position = center_p
				fx.scale = Vector2(0.4, 0.4)
				fx.z_index = 4
				get_parent().add_child(fx)
				if is_inside_tree():
					var ftw := fx.create_tween()
					ftw.tween_property(fx, "scale", Vector2(2.2, 2.2), 0.35)
					ftw.parallel().tween_property(fx, "modulate:a", 0.0, 0.35)
					ftw.tween_callback(fx.queue_free)
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				for i in range(8):
					var ang := (TAU / 8.0) * float(i)
					var spawn_p := center_p + Vector2.from_angle(ang) * 140.0
					var inward_vel := (center_p - spawn_p).normalized() * 175.0
					enemy_manager.spawn_enemy_projectile(spawn_p, inward_vel, damage * 0.65, "res://assets/svg/projectiles/majin_stare_orb.svg")
			AudioManager.play_sfx("boss_warn")
			_attack_timer = 1.75 if phase == 1 else 1.35
		"sonic_cd_warp":
			if get_parent() != null:
				var warp := Sprite2D.new()
				warp.texture = _load_svg_texture("res://assets/svg/effects/majin_cd_warp.svg", 1.0, Color(0.078, 0.259, 0.922))
				warp.position = position
				warp.z_index = 4
				get_parent().add_child(warp)
				if is_inside_tree():
					var wtw := warp.create_tween()
					wtw.tween_property(warp, "rotation", TAU, 0.55)
					wtw.parallel().tween_property(warp, "modulate:a", 0.0, 0.55)
					wtw.tween_callback(warp.queue_free)
			if is_instance_valid(player) and enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				var aim := (player.global_position - position).normalized()
				for i in range(6):
					var spread := deg_to_rad(-35.0 + 14.0 * float(i))
					enemy_manager.spawn_enemy_projectile(position, aim.rotated(spread) * 215.0, damage * 0.68, "res://assets/svg/projectiles/majin_ring_saw.svg")
			AudioManager.play_sfx("bolt")
			_attack_timer = 1.60 if phase == 1 else 1.25
		"spin_roll":
			var roll_tex := _load_svg_texture(_get_majin_roll_svg(), 0.5, Color(0.016, 0.051, 0.549))
			if sprite and roll_tex:
				sprite.texture = roll_tex
				if is_inside_tree():
					var rtw := sprite.create_tween()
					rtw.tween_property(sprite, "rotation", TAU * 3.0, 0.45)
					rtw.tween_callback(func() -> void:
						if is_instance_valid(sprite):
							sprite.rotation = 0.0
							if not _textures.is_empty():
								sprite.texture = _textures[0]
					)
			var aim := (player.global_position - position).normalized() if is_instance_valid(player) else Vector2.RIGHT
			_dash_timer = 0.45
			_dash_vel = aim * (410.0 if phase == 1 else 470.0)
			_spawn_majin_clone(position, _get_majin_clone_svg(), _get_majin_clone_modulate(), 1.35, 125.0 if phase == 1 else 148.0)
			AudioManager.play_sfx("dash")
			_attack_timer = 1.50 if phase == 1 else 1.15
		"encore_laser_cross":
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_encore_cross.svg", position, 0.7, 2.4, 0.40)
			var cross_degs: Array[float] = [45.0, 135.0, 225.0, 315.0]
			if phase >= 2:
				cross_degs = [0.0, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0]
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				for deg: float in cross_degs:
					var dir := Vector2.from_angle(deg_to_rad(deg))
					for k in range(3):
						enemy_manager.spawn_enemy_projectile(position, dir * (170.0 + 40.0 * float(k)), damage * 0.65, "res://assets/svg/projectiles/majin_note_bolt.svg")
			AudioManager.play_sfx("bolt")
			_attack_timer = 1.45 if phase == 1 else 1.10
		"mazin_mirror_wall":
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_mirror_wall.svg", position + (player.global_position - position).normalized() * 48.0, 0.8, 1.8, 0.35)
			var to_p := (player.global_position - position).normalized()
			var perp := Vector2(-to_p.y, to_p.x)
			var wall_tex := _load_svg_texture("res://assets/svg/enemies/majin_sonic_walk_0.svg", 0.5, Color(0.459, 0.369, 0.769))
			for i in range(-2, 3):
				var c_pos := position + to_p * 48.0 + perp * (float(i) * 34.0)
				c_pos.x = clampf(c_pos.x, 32.0, ARENA_SIZE - 32.0)
				c_pos.y = clampf(c_pos.y, 32.0, ARENA_SIZE - 32.0)
				var sp: Sprite2D = null
				if get_parent() != null:
					sp = Sprite2D.new()
					sp.texture = wall_tex
					sp.position = c_pos
					sp.scale = Vector2(0.92, 0.92)
					sp.modulate = Color(0.65, 0.52, 1.0, 0.80)
					sp.z_index = 4
					get_parent().add_child(sp)
				_majin_clones.append({
					"pos": c_pos,
					"life": 1.30,
					"max_life": 1.30,
					"speed": 135.0 if phase == 1 else 158.0,
					"sprite": sp
				})
				enemy_manager.spawn_enemy_projectile(c_pos, to_p * 200.0, damage * 0.62, "res://assets/svg/projectiles/majin_note_bolt.svg")
			AudioManager.play_sfx("bolt")
			_attack_timer = 1.55 if phase == 1 else 1.20
		"endless_encore_swarm":
			var center_sw: Vector2 = saved.get("target_pos", player.global_position)
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_encore_swarm.svg", center_sw, 0.6, 2.2, 0.40)
			var sw_tex := _load_svg_texture("res://assets/svg/enemies/majin_sonic_walk_0.svg", 0.5, Color(0.459, 0.369, 0.769))
			for i in range(7):
				var ang := (TAU / 7.0) * float(i) + 0.3
				var c_pos := center_sw + Vector2.from_angle(ang) * 125.0
				c_pos.x = clampf(c_pos.x, 32.0, ARENA_SIZE - 32.0)
				c_pos.y = clampf(c_pos.y, 32.0, ARENA_SIZE - 32.0)
				var sp: Sprite2D = null
				if get_parent() != null:
					sp = Sprite2D.new()
					sp.texture = sw_tex
					sp.position = c_pos
					sp.scale = Vector2(0.92, 0.92)
					sp.modulate = Color(0.65, 0.52, 1.0, 0.80)
					sp.z_index = 4
					get_parent().add_child(sp)
				_majin_clones.append({
					"pos": c_pos,
					"life": 1.40,
					"max_life": 1.40,
					"speed": 130.0 if phase == 1 else 155.0,
					"sprite": sp
				})
			AudioManager.play_sfx("boss_warn")
			_attack_timer = 1.65 if phase == 1 else 1.25
		"sega_cd_time_warp":
			GameState.boss_defeated.emit("MAJIN SONIC: [TIME_STONE] > WARP_LOOP()")
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_time_stone_warp.svg", position, 0.6, 2.3, 0.45)
			for i in range(10):
				var dir1 := Vector2.from_angle((TAU / 10.0) * float(i))
				var dir2 := Vector2.from_angle((TAU / 10.0) * float(i) + 0.31)
				enemy_manager.spawn_enemy_projectile(position, dir1 * 185.0, damage * 0.65, "res://assets/svg/projectiles/majin_ring_saw.svg")
				enemy_manager.spawn_enemy_projectile(position, dir2 * 145.0, damage * 0.60, "res://assets/svg/projectiles/majin_stare_orb.svg")
			AudioManager.play_sfx("explosion")
			_attack_timer = 1.60 if phase == 1 else 1.20
		"eternal_laugh_ring":
			var ring_pos: Vector2 = saved.get("target_pos", player.global_position if is_instance_valid(player) else position)
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_laugh_ring.svg", ring_pos, 0.5, 2.2, 0.42)
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				for i in range(12):
					var dir := Vector2.from_angle((TAU / 12.0) * float(i))
					enemy_manager.spawn_enemy_projectile(position, dir * (165.0 if i % 2 == 0 else 210.0), damage * 0.62, "res://assets/svg/projectiles/majin_ring_saw.svg")
			AudioManager.play_sfx("boss_warn")
			_attack_timer = 1.55 if phase == 1 else 1.15
		"clone_ambush_ring":
			var center_amb: Vector2 = saved.get("target_pos", player.global_position if is_instance_valid(player) else position)
			var amb_svg := _get_majin_clone_svg()
			var amb_mod := _get_majin_clone_modulate()
			var amb_count := 8 if phase >= 2 else 6
			var amb_spd := 145.0 if phase == 1 else 170.0
			for i in range(amb_count):
				var c_pos := center_amb + Vector2.from_angle((TAU / float(amb_count)) * float(i)) * 95.0
				c_pos.x = clampf(c_pos.x, 32.0, ARENA_SIZE - 32.0)
				c_pos.y = clampf(c_pos.y, 32.0, ARENA_SIZE - 32.0)
				_spawn_majin_clone(c_pos, amb_svg, amb_mod, 1.25, amb_spd)
			AudioManager.play_sfx("boss_warn")
			_attack_timer = 1.65 if phase == 1 else 1.25
		"clone_choir_barrage":
			var choir_svg := _get_majin_choir_svg()
			var choir_mod := _get_majin_clone_modulate()
			var choir_count := 4 if phase >= 2 else 3
			for i in range(choir_count):
				var c_pos := position + Vector2.from_angle((TAU / float(choir_count)) * float(i)) * 55.0
				c_pos.x = clampf(c_pos.x, 32.0, ARENA_SIZE - 32.0)
				c_pos.y = clampf(c_pos.y, 32.0, ARENA_SIZE - 32.0)
				_spawn_majin_clone(c_pos, choir_svg, choir_mod, 1.10, 110.0)
				if is_instance_valid(player) and enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
					var c_aim := (player.global_position - c_pos).normalized()
					enemy_manager.spawn_enemy_projectile(c_pos, c_aim * 205.0, damage * 0.65, "res://assets/svg/projectiles/majin_note_bolt.svg")
			AudioManager.play_sfx("bolt")
			_attack_timer = 1.45 if phase == 1 else 1.10
		"mazin_mirror_wall":
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_mirror_wall.svg", position + (player.global_position - position).normalized() * 48.0, 0.8, 1.8, 0.35)
			var to_p := (player.global_position - position).normalized()
			var perp := Vector2(-to_p.y, to_p.x)
			var wall_tex := _load_svg_texture("res://assets/svg/enemies/majin_sonic_walk_0.svg", 0.5, Color(0.459, 0.369, 0.769))
			for i in range(-2, 3):
				var c_pos := position + to_p * 48.0 + perp * (float(i) * 34.0)
				c_pos.x = clampf(c_pos.x, 32.0, ARENA_SIZE - 32.0)
				c_pos.y = clampf(c_pos.y, 32.0, ARENA_SIZE - 32.0)
				var sp: Sprite2D = null
				if get_parent() != null:
					sp = Sprite2D.new()
					sp.texture = wall_tex
					sp.position = c_pos
					sp.scale = Vector2(0.92, 0.92)
					sp.modulate = Color(0.65, 0.52, 1.0, 0.80)
					sp.z_index = 4
					get_parent().add_child(sp)
				_majin_clones.append({
					"pos": c_pos,
					"life": 1.30,
					"max_life": 1.30,
					"speed": 135.0 if phase == 1 else 158.0,
					"sprite": sp
				})
				enemy_manager.spawn_enemy_projectile(c_pos, to_p * 200.0, damage * 0.62, "res://assets/svg/projectiles/majin_note_bolt.svg")
			AudioManager.play_sfx("bolt")
			_attack_timer = 1.55 if phase == 1 else 1.20
		"endless_encore_swarm":
			var center_sw: Vector2 = saved.get("target_pos", player.global_position)
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_encore_swarm.svg", center_sw, 0.6, 2.2, 0.40)
			var sw_tex := _load_svg_texture("res://assets/svg/enemies/majin_sonic_walk_0.svg", 0.5, Color(0.459, 0.369, 0.769))
			for i in range(7):
				var ang := (TAU / 7.0) * float(i) + 0.3
				var c_pos := center_sw + Vector2.from_angle(ang) * 125.0
				c_pos.x = clampf(c_pos.x, 32.0, ARENA_SIZE - 32.0)
				c_pos.y = clampf(c_pos.y, 32.0, ARENA_SIZE - 32.0)
				var sp: Sprite2D = null
				if get_parent() != null:
					sp = Sprite2D.new()
					sp.texture = sw_tex
					sp.position = c_pos
					sp.scale = Vector2(0.92, 0.92)
					sp.modulate = Color(0.65, 0.52, 1.0, 0.80)
					sp.z_index = 4
					get_parent().add_child(sp)
				_majin_clones.append({
					"pos": c_pos,
					"life": 1.40,
					"max_life": 1.40,
					"speed": 130.0 if phase == 1 else 155.0,
					"sprite": sp
				})
			AudioManager.play_sfx("boss_warn")
			_attack_timer = 1.65 if phase == 1 else 1.25
		"sega_cd_time_warp":
			GameState.boss_defeated.emit("MAJIN SONIC: [TIME_STONE] > WARP_LOOP()")
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_time_stone_warp.svg", position, 0.6, 2.3, 0.45)
			for i in range(10):
				var dir1 := Vector2.from_angle((TAU / 10.0) * float(i))
				var dir2 := Vector2.from_angle((TAU / 10.0) * float(i) + 0.31)
				enemy_manager.spawn_enemy_projectile(position, dir1 * 185.0, damage * 0.65, "res://assets/svg/projectiles/majin_ring_saw.svg")
				enemy_manager.spawn_enemy_projectile(position, dir2 * 145.0, damage * 0.60, "res://assets/svg/projectiles/majin_stare_orb.svg")
			AudioManager.play_sfx("explosion")
			_attack_timer = 1.60 if phase == 1 else 1.20
		"double_clone_ambush":
			GameState.boss_defeated.emit("MAJIN SONIC: [DOUBLE_AMBUSH] > FUN IS INFINITE!")
			var center_dbl: Vector2 = saved.get("target_pos", player.global_position if is_instance_valid(player) else position)
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_double_ambush_ring.svg", center_dbl, 0.55, 2.4, 0.40)
			var dbl_svg := _get_majin_clone_svg()
			var dbl_mod := _get_majin_clone_modulate()
			var dbl_ring_col := _get_majin_ring_color()
			var pts: Array = saved.get("points", [])
			for p in pts:
				_spawn_majin_clone(p as Vector2, dbl_svg, dbl_mod, 1.10, 178.0, dbl_ring_col)
			AudioManager.play_sfx("boss_warn")
			_attack_timer = 1.45
		"rhythm_note_spiral":
			GameState.boss_defeated.emit("MAJIN SONIC: [RHYTHM_SPIRAL] > ♪ ♫ ♪")
			_show_majin_quote_svg("res://assets/svg/ui/majin_quote_endless_chart.svg")
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_rhythm_spiral.svg", position, 0.6, 2.3, 0.45)
			_fire_majin_spiral_beat(0)
			_majin_spiral_beats_left = 4
			_majin_spiral_beat_idx = 1
			_majin_spiral_beat_timer = 0.13
			_attack_timer = 1.40
		"sega_flash_double_ring":
			GameState.boss_defeated.emit("MAJIN SONIC: [SEGA_DOUBLE_RING] > ∞")
			_show_majin_quote_svg("res://assets/svg/ui/majin_quote_sega_enterprises.svg")
			var ring_center: Vector2 = saved.get("target_pos", player.global_position if is_instance_valid(player) else position)
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_sega_double_ring.svg", ring_center, 0.45, 2.6, 0.42)
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_sega_flash.svg", ring_center, 0.40, 2.1, 0.35)
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				for i in range(10):
					var ang := (TAU / 10.0) * float(i)
					var outer_p := ring_center + Vector2.from_angle(ang) * 155.0
					var inward_vel := (ring_center - outer_p).normalized() * 185.0
					enemy_manager.spawn_enemy_projectile(outer_p, inward_vel, damage * 0.64, "res://assets/svg/projectiles/majin_stare_orb.svg")
					enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang + PI / 10.0) * 205.0, damage * 0.64, "res://assets/svg/projectiles/majin_ring_saw.svg")
			AudioManager.play_sfx("boss_warn")
			_attack_timer = 1.45


func _execute_slam_impact() -> void:
	AudioManager.play_sfx("explosion")
	player.trigger_screen_shake(3.5)
	if player.global_position.distance_to(position) <= 44.0:
		player.take_damage(damage * 1.2)
	_attack_timer = 2.2 if phase == 1 else 1.6


var _deflect_until_ms: int = 0


func take_damage(amount: float) -> void:
	if is_dead:
		return
	var final_amount := amount * (0.35 if _block_timer > 0.0 else 1.0)
	if _block_timer > 0.0 and player != null and enemy_manager != null and enemy_manager.has_method("spawn_enemy_projectile"):
		var now_ms := Time.get_ticks_msec()
		if now_ms >= _deflect_until_ms:
			_deflect_until_ms = now_ms + 350
			var aim := (player.global_position - position).normalized()
			enemy_manager.spawn_enemy_projectile(position, aim * 175.0, damage * 0.45, _get_boss_proj_svg())
	hp = maxf(0.0, hp - final_amount)
	_hit_flash_timer = 0.10
	if sprite:
		sprite.modulate = Color(1.0, 0.4, 0.4, 1.0)
	GameState.boss_hp_changed.emit(hp, max_hp)

	if phase == 1 and hp > 0.0 and hp <= max_hp * 0.5:
		_trigger_phase_2_evolution()
	if boss_id == "h4ck3r" and phase == 2 and hp > 0.0 and hp <= max_hp * 0.25:
		_trigger_phase_3_max_hax()

	if hp <= 0.0:
		is_dead = true
		Engine.time_scale = 1.0
		GameState.controls_reversed = false
		_cleanup_majin_fx()
		GameState.boss_defeated.emit(boss_name)
		if boss_id == "void_harbinger":
			SaveManager.unlock_achievement("harbinger_down")
		boss_killed.emit(boss_id, position, xp_value)
		_active_telegraph.clear()
		queue_redraw()
		var tw := create_tween()
		tw.tween_property(self, "modulate:a", 0.0, 0.35)
		tw.tween_callback(queue_free)


func _trigger_phase_3_max_hax() -> void:
	phase = 3
	if _ally_king != null and is_instance_valid(_ally_king):
		_ban_target(_ally_king, "H4CK3R: [BAN HAMMER] > /ban The_King")
		_ally_king = null
		if is_instance_valid(player):
			player.heal(player.max_hp)
	speed *= 1.05
	damage *= 1.45
	GameState.boss_hp_changed.emit(hp, max_hp)
	GameState.boss_defeated.emit("H4CK3R: [KERNEL_PANIC // PHASE 3] > ALL_HAX_OVERCLOCKED()")
	AudioManager.play_sfx("boss_spawn")
	if player and player.has_method("trigger_screen_shake"):
		player.trigger_screen_shake(14.0, 0.35)
	if sprite:
		var tw := create_tween()
		tw.tween_property(sprite, "scale", Vector2(1.45, 1.45), 0.16)
		tw.tween_property(sprite, "scale", Vector2(1.24, 1.24), 0.20)
		sprite.modulate = Color(1.0, 0.25, 0.35, 1.0)


func _trigger_phase_2_evolution() -> void:
	if boss_id == "majin_sonic":
		_trigger_majin_phase_2()
		return
	phase = 2
	speed *= 1.15
	damage *= 1.10
	hp = maxf(hp, max_hp * 0.60)
	GameState.boss_hp_changed.emit(hp, max_hp)
	AudioManager.play_sfx("boss_spawn")
	if player and player.has_method("trigger_screen_shake"):
		player.trigger_screen_shake(3.2, 0.25)

	if sprite:
		var tw := create_tween()
		tw.tween_property(sprite, "scale", Vector2(1.38, 1.38), 0.18)
		tw.tween_property(sprite, "scale", Vector2(1.18, 1.18), 0.22)

	var ring_col := Color(0.969, 0.145, 0.306, 0.95)
	match boss_id:
		"thorn_warden":
			ring_col = Color(0.392, 0.875, 0.420, 0.95)
		"rune_sovereign":
			ring_col = Color(0.616, 0.306, 0.867, 0.95)
		"glacial_monarch":
			ring_col = Color(0.298, 0.788, 0.941, 0.95)
		"crimson_seraph":
			ring_col = Color(0.969, 0.145, 0.306, 0.95)

	if DisplayServer.get_name() != "headless":
		var sp := Sprite2D.new()
		sp.texture = SimBridge.load_texture_or_fallback(_get_boss_ability_svg(), Vector2i(32, 32), ring_col)
		sp.position = position
		sp.modulate = ring_col
		sp.scale = Vector2(0.6, 0.6)
		sp.z_index = 6
		get_parent().add_child(sp)
		var rtw := create_tween()
		rtw.tween_property(sp, "scale", Vector2(3.6, 3.6), 0.35)
		rtw.parallel().tween_property(sp, "modulate:a", 0.0, 0.38)
		rtw.tween_callback(sp.queue_free)

	# Unique evolved ability burst
	if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
		var count := 12 if boss_id in ["rune_sovereign", "crimson_seraph"] else 10
		var proj_svg := _get_boss_proj_svg()
		for i in range(count):
			var ang := (TAU / float(count)) * float(i)
			enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang) * 145.0, damage * 0.9, proj_svg)
	_summon_boss_troops(6)


func _trigger_majin_phase_2() -> void:
	phase = 2
	speed *= 1.15
	damage *= 1.10
	hp = maxf(hp, max_hp * 0.60)
	_hit_flash_timer = 0.0
	GameState.boss_hp_changed.emit(hp, max_hp)
	GameState.boss_defeated.emit("MAJIN SONIC: ENCORE ACT! FUN IS INFINITE!")
	AudioManager.play_sfx("boss_spawn")
	if is_inside_tree():
		_show_majin_quote_svg("res://assets/svg/ui/majin_quote_fun_is_infinite.svg")
	if player and player.has_method("trigger_screen_shake"):
		player.trigger_screen_shake(4.5, 0.25)
	if sprite:
		sprite.modulate = Color.WHITE
		if is_inside_tree() and DisplayServer.get_name() != "headless":
			sprite.scale = Vector2(1.26, 1.26)
			var tw := sprite.create_tween()
			tw.tween_property(sprite, "scale", Vector2.ONE, 0.24).set_ease(Tween.EASE_OUT)
		else:
			sprite.scale = Vector2.ONE
	_spawn_lavender_shockwave(position, 92.0, "res://assets/svg/effects/majin_infinite_shockwave.svg", 3.8)
	if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
		for i in range(12):
			var ang := (TAU / 12.0) * float(i)
			enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang) * 175.0, damage * 0.72, "res://assets/svg/projectiles/majin_note_bolt.svg")


func _summon_boss_troops(count: int) -> void:
	if not _uses_generic_phase2_minions():
		return
	if not enemy_manager or not enemy_manager.has_method("spawn_enemy"):
		return
	var troop_id := "ember_imp"
	match boss_id:
		"thorn_warden":
			troop_id = "thorn_wisp"
		"rune_sovereign":
			troop_id = "rune_sentinel"
		"glacial_monarch":
			troop_id = "frost_wraith"
		"crimson_seraph":
			troop_id = "blood_zealot"
		"void_harbinger":
			troop_id = "ember_imp"
		"the_king":
			troop_id = "mini_prince"
	for i in range(count):
		var ang := (TAU / float(count)) * float(i)
		var offset := Vector2.from_angle(ang) * 38.0
		enemy_manager.spawn_enemy(troop_id, position + offset, 1.0, 1.0)


func _get_boss_proj_svg() -> String:
	match boss_id:
		"thorn_warden":
			return "res://assets/svg/projectiles/boss_thorn_spear.svg"
		"rune_sovereign":
			return "res://assets/svg/projectiles/boss_rune_orb.svg"
		"glacial_monarch":
			return "res://assets/svg/projectiles/boss_ice_lance.svg"
		"crimson_seraph":
			return "res://assets/svg/projectiles/boss_blood_scythe.svg"
		"the_prince", "the_king":
			return "res://assets/svg/projectiles/royal_lance.svg"
		"h4ck3r":
			return "res://assets/svg/projectiles/glitch_bolt.svg"
		"majin_sonic":
			return "res://assets/svg/projectiles/majin_stare_orb.svg"
		_:
			return "res://assets/svg/projectiles/boss_ember_proj.svg"


var _ally_prince: Sprite2D = null
var _ally_king: Sprite2D = null
var _ally_fire_timer: float = 1.0
var _hacker_at_prince_timer: float = 1.4
var _ban_triggered: bool = false


func _spawn_ally_prince() -> void:
	if get_parent() == null or player == null:
		return
	_ally_prince = Sprite2D.new()
	if ResourceLoader.exists("res://assets/svg/bosses/the_prince_idle_0.svg"):
		_ally_prince.texture = load("res://assets/svg/bosses/the_prince_idle_0.svg")
	_ally_prince.position = player.global_position + Vector2(-42, -20)
	_ally_prince.z_index = 4
	get_parent().add_child(_ally_prince)
	GameState.boss_defeated.emit("THE PRINCE: I'll help you take down this anomaly!")


func _step_allies(delta: float) -> void:
	if not _ban_triggered and phase == 2:
		_ban_triggered = true
		_trigger_ban_hammer_sequence()
	var t := float(Time.get_ticks_msec()) * 0.0018
	if _ally_prince != null and is_instance_valid(_ally_prince):
		var target_p := position + Vector2(cos(t), sin(t)) * 95.0
		_ally_prince.position = _ally_prince.position.lerp(target_p, clampf(delta * 3.5, 0.0, 1.0))
		_ally_prince.flip_h = position.x < _ally_prince.position.x
		_hacker_at_prince_timer -= delta
		if _hacker_at_prince_timer <= 0.0 and get_parent() != null and ResourceLoader.exists("res://assets/svg/projectiles/glitch_bolt.svg"):
			_hacker_at_prince_timer = 1.4
			var gproj := Sprite2D.new()
			gproj.texture = load("res://assets/svg/projectiles/glitch_bolt.svg")
			gproj.position = position
			gproj.z_index = 5
			get_parent().add_child(gproj)
			var gtw := gproj.create_tween()
			gtw.tween_property(gproj, "position", _ally_prince.position, 0.24)
			gtw.tween_callback(func() -> void:
				if is_instance_valid(gproj):
					gproj.queue_free()
				if _ally_prince != null and is_instance_valid(_ally_prince):
					_ally_prince.modulate = Color(1.0, 0.35, 0.35, 1.0)
					if is_inside_tree() and get_tree() != null:
						get_tree().create_timer(0.10).timeout.connect(func() -> void:
							if _ally_prince != null and is_instance_valid(_ally_prince):
								_ally_prince.modulate = Color.WHITE
						)
			)
	if _ally_king != null and is_instance_valid(_ally_king):
		var target_k := position + Vector2(cos(t + PI), sin(t + PI)) * 110.0
		_ally_king.position = _ally_king.position.lerp(target_k, clampf(delta * 3.2, 0.0, 1.0))
		_ally_king.flip_h = position.x < _ally_king.position.x
	if (_ally_prince != null and is_instance_valid(_ally_prince)) or (_ally_king != null and is_instance_valid(_ally_king)):
		_ally_fire_timer -= delta
		if _ally_fire_timer <= 0.0:
			_ally_fire_timer = 0.85
			var shooter := _ally_king if (_ally_king != null and is_instance_valid(_ally_king)) else _ally_prince
			if shooter != null and get_parent() != null and ResourceLoader.exists("res://assets/svg/projectiles/royal_lance.svg"):
				var proj := Sprite2D.new()
				proj.texture = load("res://assets/svg/projectiles/royal_lance.svg")
				proj.position = shooter.position
				proj.rotation = (position - shooter.position).angle()
				proj.z_index = 5
				get_parent().add_child(proj)
				var ptw := proj.create_tween()
				ptw.tween_property(proj, "position", position, 0.22)
				ptw.tween_callback(func() -> void:
					if is_instance_valid(proj):
						proj.queue_free()
					if not is_dead:
						take_damage(85.0)
				)
			else:
				take_damage(85.0)
			AudioManager.play_sfx("bolt")


func _ban_target(target_node: Sprite2D, msg: String) -> void:
	if target_node == null or not is_instance_valid(target_node):
		return
	GameState.boss_defeated.emit(msg)
	var pos := target_node.position
	if get_parent() != null:
		if ResourceLoader.exists("res://assets/svg/effects/ban_hammer.svg"):
			var hm := Sprite2D.new()
			hm.texture = load("res://assets/svg/effects/ban_hammer.svg")
			hm.position = pos + Vector2(0, -64)
			hm.scale = Vector2(2.2, 2.2)
			hm.z_index = 6
			get_parent().add_child(hm)
			var htw := hm.create_tween()
			htw.tween_property(hm, "position", pos, 0.55).set_ease(Tween.EASE_IN)
			htw.tween_property(hm, "modulate:a", 0.0, 0.55)
			htw.chain().tween_callback(hm.queue_free)
		if ResourceLoader.exists("res://assets/svg/effects/ban_slam.svg"):
			var sl := Sprite2D.new()
			sl.texture = load("res://assets/svg/effects/ban_slam.svg")
			sl.position = pos
			sl.scale = Vector2(0.9, 0.9)
			sl.z_index = 5
			get_parent().add_child(sl)
			var stw := sl.create_tween()
			stw.set_parallel(true)
			stw.tween_property(sl, "scale", Vector2(3.0, 3.0), 0.70)
			stw.tween_property(sl, "modulate:a", 0.0, 0.70)
			stw.chain().tween_callback(sl.queue_free)
	if is_inside_tree() and get_tree() != null:
		get_tree().create_timer(0.55).timeout.connect(func() -> void:
			if is_instance_valid(player):
				player.trigger_screen_shake(9.0)
			AudioManager.play_sfx("explosion")
			if is_instance_valid(target_node):
				target_node.queue_free()
		)
	elif is_instance_valid(target_node):
		target_node.queue_free()


func _trigger_ban_hammer_sequence() -> void:
	_ban_target(_ally_prince, "H4CK3R: [BAN HAMMER] > /ban The_Prince")
	_ally_prince = null
	if not is_inside_tree() or get_tree() == null:
		return
	get_tree().create_timer(2.4).timeout.connect(func() -> void:
		if is_dead or not GameState.is_run_active or get_parent() == null or not is_instance_valid(player):
			return
		_ally_king = Sprite2D.new()
		if ResourceLoader.exists("res://assets/svg/bosses/the_king_idle_0.svg"):
			_ally_king.texture = load("res://assets/svg/bosses/the_king_idle_0.svg")
		_ally_king.position = player.global_position + Vector2(42, -24)
		_ally_king.z_index = 4
		get_parent().add_child(_ally_king)
		GameState.boss_defeated.emit("THE KING: You dare ban my son?! Face the Crown!")
	)


var _hacker_aura_nodes: Array[Sprite2D] = []
var _hacker_aura_angle: float = 0.0


func _spawn_hacker_aura() -> void:
	var paths := [
		"res://assets/svg/effects/hack_sym_01.svg",
		"res://assets/svg/effects/hack_sym_code.svg",
		"res://assets/svg/effects/hack_sym_skull.svg",
	]
	for i in range(6):
		var p: String = paths[i % paths.size()]
		if ResourceLoader.exists(p):
			var sp := Sprite2D.new()
			sp.texture = load(p)
			sp.scale = Vector2(0.85, 0.85)
			sp.modulate = Color(1.0, 1.0, 1.0, 0.85)
			sp.z_index = 2
			add_child(sp)
			_hacker_aura_nodes.append(sp)


var _pulse_blink_timer: float = 2.4
var _timer_range_timer: float = 4.5
var _lag_range_timer: float = 6.0
var _backtrack_timer: float = 7.5
var _backtrack_saved_pos: Vector2 = Vector2.ZERO


func _step_hacker_passives(delta: float) -> void:
	# PulseBlink: frequent lateral micro-blink + 4-way glitch pulse.
	_pulse_blink_timer -= delta
	if _pulse_blink_timer <= 0.0:
		_pulse_blink_timer = 1.7 if phase >= 2 else 2.4
		if is_instance_valid(player):
			var offset := Vector2.from_angle(randf() * TAU) * randf_range(55.0, 90.0)
			position += offset
			_clamp_pos()
			var proj_svg := _get_boss_proj_svg()
			for deg in [0.0, 90.0, 180.0, 270.0]:
				enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(deg_to_rad(deg)) * 170.0, damage * 0.45, proj_svg)
	# TimerRange: teleport near player, trigger lag stutter, and speed up.
	_timer_range_timer -= delta
	if _timer_range_timer <= 0.0:
		_timer_range_timer = 4.5
		if is_instance_valid(player):
			position = player.global_position + Vector2.from_angle(randf() * TAU) * randf_range(70.0, 120.0)
			_clamp_pos()
		speed = minf(speed * 1.06, 130.0)
		_attack_timer = maxf(0.15, _attack_timer - 0.35)
		Engine.time_scale = 0.25
		if is_inside_tree() and get_tree() != null:
			get_tree().create_timer(0.22, true, false, true).timeout.connect(func() -> void:
				Engine.time_scale = 1.0
			)
	# LagRange: proximity lag spike when player is within 160px.
	_lag_range_timer -= delta
	if _lag_range_timer <= 0.0:
		_lag_range_timer = 6.0
		if is_instance_valid(player) and position.distance_to(player.global_position) <= 160.0:
			GameState.boss_defeated.emit("H4CK3R: [LAG_RANGE] > packet_jitter()")
			Engine.time_scale = 0.20
			if is_inside_tree() and get_tree() != null:
				get_tree().create_timer(0.28, true, false, true).timeout.connect(func() -> void:
					Engine.time_scale = 1.0
				)
	# Backtrack: periodically rewinds position and recovers 8 HP.
	_backtrack_timer -= delta
	if _backtrack_timer <= 0.0:
		_backtrack_timer = 7.5
		if _backtrack_saved_pos != Vector2.ZERO:
			position = _backtrack_saved_pos
			_clamp_pos()
			hp = minf(max_hp, hp + 8.0)
			GameState.boss_hp_changed.emit(hp, max_hp)
			GameState.boss_defeated.emit("H4CK3R: [BACKTRACK] > rolling_back_state()")
		_backtrack_saved_pos = position


func _step_hacker_aura(delta: float) -> void:
	_hacker_aura_angle += delta * 2.2
	var cnt := _hacker_aura_nodes.size()
	for i in range(cnt):
		var sp := _hacker_aura_nodes[i]
		if is_instance_valid(sp):
			var ang := _hacker_aura_angle + (TAU / float(cnt)) * float(i)
			sp.position = Vector2(cos(ang), sin(ang)) * 34.0


func _get_boss_ability_svg() -> String:
	match boss_id:
		"thorn_warden":
			return "res://assets/svg/effects/boss_ability_thorn.svg"
		"rune_sovereign":
			return "res://assets/svg/effects/boss_ability_rune.svg"
		"glacial_monarch":
			return "res://assets/svg/effects/boss_ability_glacial.svg"
		"crimson_seraph":
			return "res://assets/svg/effects/boss_ability_crimson.svg"
		"majin_sonic":
			return "res://assets/svg/effects/majin_infinite_shockwave.svg"
		_:
			return "res://assets/svg/effects/boss_roar.svg"


func _spawn_majin_clone(c_pos: Vector2, clone_svg: String, mod_col: Color, life_sec: float, move_spd: float, spawn_ring_col: Color = Color.TRANSPARENT) -> void:
	var clone_tex := _load_svg_texture(clone_svg, 0.5, Color(0.459, 0.369, 0.769))
	var sp: Sprite2D = null
	if get_parent() != null:
		sp = Sprite2D.new()
		sp.texture = clone_tex
		sp.position = c_pos
		sp.scale = Vector2(0.92, 0.92)
		sp.modulate = mod_col
		sp.z_index = 4
		get_parent().add_child(sp)
	_majin_clones.append({
		"pos": c_pos,
		"life": life_sec,
		"max_life": life_sec,
		"speed": move_spd,
		"sprite": sp
	})
	if spawn_ring_col != Color.TRANSPARENT:
		_majin_rings.append({
			"pos": c_pos,
			"radius": 6.0,
			"max_radius": 28.0,
			"life": 0.25,
			"max_life": 0.25,
			"color": spawn_ring_col
		})


func _step_majin_effects(delta: float) -> void:
	var needs_redraw := not _majin_rings.is_empty() or not _majin_afterimages.is_empty()
	if _majin_note_beats_left > 0:
		_majin_note_beat_timer -= delta
		if _majin_note_beat_timer <= 0.0:
			_fire_majin_note_beat(_majin_note_beat_idx)
			_majin_note_beat_idx += 1
			_majin_note_beats_left -= 1
			_majin_note_beat_timer = 0.22 if phase == 1 else 0.17
	if _majin_spiral_beats_left > 0:
		_majin_spiral_beat_timer -= delta
		if _majin_spiral_beat_timer <= 0.0:
			_fire_majin_spiral_beat(_majin_spiral_beat_idx)
			_majin_spiral_beat_idx += 1
			_majin_spiral_beats_left -= 1
			_majin_spiral_beat_timer = 0.13
	_step_majin_clones(delta)
	_step_majin_afterimages(delta)
	_step_majin_rings(delta)
	if needs_redraw:
		queue_redraw()


func _step_majin_clones(delta: float) -> void:
	for i in range(_majin_clones.size() - 1, -1, -1):
		var c: Dictionary = _majin_clones[i]
		var life := float(c["life"]) - delta
		c["life"] = life
		var c_pos: Vector2 = c["pos"]
		var to_p := player.global_position - c_pos
		if to_p.length_squared() > 1.0:
			c_pos += to_p.normalized() * float(c["speed"]) * delta
			c_pos.x = clampf(c_pos.x, 24.0, ARENA_SIZE - 24.0)
			c_pos.y = clampf(c_pos.y, 24.0, ARENA_SIZE - 24.0)
			c["pos"] = c_pos
		var sp: Variant = c.get("sprite", null)
		if sp is Sprite2D and is_instance_valid(sp):
			sp.position = c_pos
			sp.flip_h = to_p.x < 0.0
			sp.modulate.a = 0.55 + 0.25 * absf(sin(life * 14.0))
		if life <= 0.0 or c_pos.distance_to(player.global_position) <= 22.0:
			if c_pos.distance_to(player.global_position) <= 36.0:
				player.take_damage(damage * 0.55)
			_majin_rings.append({
				"pos": c_pos,
				"radius": 8.0,
				"max_radius": 38.0,
				"life": 0.24,
				"max_life": 0.24,
				"color": _get_majin_clone_pop_ring_color()
			})
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_clone_pop.svg", c_pos, 0.75, 1.85, 0.25)
			if sp is Sprite2D and is_instance_valid(sp):
				sp.queue_free()
			AudioManager.play_sfx("hit")
			if is_instance_valid(player):
				player.heal(2.0)
			_majin_clones.remove_at(i)


func _step_majin_afterimages(delta: float) -> void:
	for i in range(_majin_afterimages.size() - 1, -1, -1):
		var a: Dictionary = _majin_afterimages[i]
		var t := float(a["timer"]) - delta
		a["timer"] = t
		var a_pos: Vector2 = a["pos"]
		var prog := 1.0 - clampf(t / float(a["max_timer"]), 0.0, 1.0)
		var sp: Variant = a.get("sprite", null)
		if sp is Sprite2D and is_instance_valid(sp):
			var pulse := 1.0 + prog * 0.28
			sp.scale = Vector2(pulse, pulse)
			sp.modulate = _get_majin_afterimage_modulate(prog)
		if t <= 0.0:
			if player.global_position.distance_to(a_pos) <= 56.0:
				player.take_damage(damage * 0.85)
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				for k in range(8):
					var ang := (TAU / 8.0) * float(k)
					enemy_manager.spawn_enemy_projectile(a_pos, Vector2.from_angle(ang) * 165.0, damage * 0.62, "res://assets/svg/projectiles/majin_stare_orb.svg")
			_spawn_lavender_shockwave(a_pos, 62.0, "res://assets/svg/effects/majin_vision_burst.svg", 2.5)
			player.trigger_screen_shake(4.5, 0.20)
			AudioManager.play_sfx("explosion")
			if sp is Sprite2D and is_instance_valid(sp):
				sp.queue_free()
			_majin_afterimages.remove_at(i)


func _step_majin_rings(delta: float) -> void:
	for i in range(_majin_rings.size() - 1, -1, -1):
		var r: Dictionary = _majin_rings[i]
		var life := float(r["life"]) - delta
		if life <= 0.0:
			_majin_rings.remove_at(i)
		else:
			r["life"] = life
			var t := 1.0 - (life / float(r["max_life"]))
			r["radius"] = lerpf(8.0, float(r["max_radius"]), t)


func _fire_majin_note_beat(beat_idx: int) -> void:
	if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
		var card_spd := 190.0 if phase == 1 else 215.0
		var diag_spd := 175.0 if phase == 1 else 200.0
		var note_svg := "res://assets/svg/projectiles/majin_note_bolt.svg"
		if beat_idx % 2 == 0 or beat_idx >= 3:
			for k in range(4):
				var ang := (TAU / 4.0) * float(k)
				enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang) * card_spd, damage * 0.58, note_svg)
		if beat_idx % 2 == 1 or beat_idx >= 3:
			for k in range(4):
				var ang := PI * 0.25 + (TAU / 4.0) * float(k)
				enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang) * diag_spd, damage * 0.58, note_svg)
	_majin_rings.append({
		"pos": position,
		"radius": 8.0,
		"max_radius": 34.0,
		"life": 0.18,
		"max_life": 0.18,
		"color": _get_majin_ring_color()
	})
	AudioManager.play_sfx("bolt", 0.14)


func _fire_majin_spiral_beat(beat_idx: int) -> void:
	if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
		var base_ang := float(beat_idx) * 0.42
		var spd := 205.0 + float(beat_idx) * 10.0
		for k in range(4):
			var ang := base_ang + (TAU / 4.0) * float(k)
			enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang) * spd, damage * 0.60, "res://assets/svg/projectiles/majin_treble_note.svg")
	_majin_rings.append({
		"pos": position,
		"radius": 8.0,
		"max_radius": 36.0,
		"life": 0.16,
		"max_life": 0.16,
		"color": Color(0.68, 0.52, 1.0, 0.82)
	})
	AudioManager.play_sfx("bolt", 0.14)


func _spawn_lavender_shockwave(center: Vector2, max_rad: float, svg_path: String = "res://assets/svg/effects/majin_infinite_shockwave.svg", end_scale: float = 3.5) -> void:
	_majin_rings.append({
		"pos": center,
		"radius": 10.0,
		"max_radius": max_rad,
		"life": 0.40,
		"max_life": 0.40,
		"color": Color(0.62, 0.45, 1.0, 0.95)
	})
	_majin_rings.append({
		"pos": center,
		"radius": 6.0,
		"max_radius": max_rad * 0.72,
		"life": 0.30,
		"max_life": 0.30,
		"color": Color(0.84, 0.72, 1.0, 0.90)
	})
	_spawn_majin_effect_sprite(svg_path, center, 0.65, end_scale, 0.38)


func _spawn_majin_effect_sprite(svg_path: String, pos: Vector2, start_scale: float, end_scale: float, duration: float) -> void:
	if get_parent() == null:
		return
	var sp := Sprite2D.new()
	sp.texture = _load_svg_texture(svg_path, 1.0, Color(0.58, 0.44, 0.98))
	sp.position = pos
	sp.scale = Vector2(start_scale, start_scale)
	sp.modulate = Color(0.92, 0.84, 1.0, 0.95)
	sp.z_index = 5
	get_parent().add_child(sp)
	_majin_fx_sprites.append(sp)
	if is_inside_tree():
		var tw := sp.create_tween()
		tw.set_parallel(true)
		tw.tween_property(sp, "scale", Vector2(end_scale, end_scale), duration).set_ease(Tween.EASE_OUT)
		tw.tween_property(sp, "modulate:a", 0.0, duration)
		tw.chain().tween_callback(func() -> void:
			_majin_fx_sprites.erase(sp)
			if is_instance_valid(sp):
				sp.queue_free()
		)


func _show_majin_quote_svg(svg_path: String) -> void:
	if not is_inside_tree() or get_tree() == null:
		return
	var tex := _load_svg_texture(svg_path, 1.0, Color(0.459, 0.369, 0.769))
	if tex == null:
		return
	var layer := CanvasLayer.new()
	layer.layer = 85
	get_tree().root.add_child(layer)
	_majin_quote_layers.append(layer)
	var rect := TextureRect.new()
	rect.texture = tex
	rect.custom_minimum_size = Vector2(240, 32)
	rect.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	rect.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	rect.set_anchors_and_offsets_preset(Control.PRESET_CENTER_TOP)
	rect.offset_left = -120
	rect.offset_right = 120
	rect.offset_top = 68
	rect.offset_bottom = 100
	rect.modulate.a = 0.0
	layer.add_child(rect)
	var tw := layer.create_tween()
	tw.tween_property(rect, "modulate:a", 1.0, 0.14)
	tw.tween_interval(1.1)
	tw.tween_property(rect, "modulate:a", 0.0, 0.25)
	tw.tween_callback(func() -> void:
		_majin_quote_layers.erase(layer)
		if is_instance_valid(layer):
			layer.queue_free()
	)


func _cleanup_majin_fx() -> void:
	_majin_note_beats_left = 0
	_majin_spiral_beats_left = 0
	for c in _majin_clones:
		var sp: Variant = c.get("sprite", null)
		if sp is Sprite2D and is_instance_valid(sp):
			sp.queue_free()
	_majin_clones.clear()
	for a in _majin_afterimages:
		var sp: Variant = a.get("sprite", null)
		if sp is Sprite2D and is_instance_valid(sp):
			sp.queue_free()
	_majin_afterimages.clear()
	for fx in _majin_fx_sprites:
		if is_instance_valid(fx):
			fx.queue_free()
	_majin_fx_sprites.clear()
	for ql in _majin_quote_layers:
		if is_instance_valid(ql):
			ql.queue_free()
	_majin_quote_layers.clear()
	_majin_rings.clear()


func _update_visuals(delta: float) -> void:
	if _hit_flash_timer > 0.0:
		_hit_flash_timer = maxf(0.0, _hit_flash_timer - delta)
		if _hit_flash_timer <= 0.0 and sprite:
			sprite.modulate = _get_base_sprite_modulate()

	if _is_intro_locked():
		return
	if _is_majin_boss() and _dash_timer > 0.0:
		return
	if sprite and _textures.size() > 1:
		_anim_timer += delta
		if _anim_timer >= 0.25:
			_anim_timer = 0.0
			_anim_frame = (_anim_frame + 1) % _textures.size()
			sprite.texture = _textures[_anim_frame]


func _draw() -> void:
	if _block_timer > 0.0:
		draw_arc(Vector2.ZERO, radius + 8.0, 0.0, TAU, 28, Color(0.98, 0.84, 0.28, 0.85), 2.5)
	for r in _majin_rings:
		var alpha := clampf(float(r["life"]) / float(r["max_life"]), 0.0, 1.0)
		var col: Color = r["color"]
		col.a *= alpha
		draw_arc(to_local(r["pos"] as Vector2), float(r["radius"]), 0.0, TAU, 32, col, 2.5)
	for a in _majin_afterimages:
		var prog := 1.0 - clampf(float(a["timer"]) / float(a["max_timer"]), 0.0, 1.0)
		var lp := to_local(a["pos"] as Vector2)
		var ai_cols := _get_majin_afterimage_draw_colors(prog)
		draw_circle(lp, 56.0 * prog, ai_cols[0])
		draw_arc(lp, 56.0, 0.0, TAU, 28, ai_cols[1], 1.8)
	if _active_telegraph.is_empty():
		return
	var t_type: String = _active_telegraph["type"]
	var progress := 1.0 - clampf(float(_active_telegraph["timer"]) / float(_active_telegraph["max_timer"]), 0.0, 1.0)
	var fill_col := Color(0.969, 0.145, 0.306, 0.18 + progress * 0.28)
	var border_col := Color(0.969, 0.145, 0.306, 0.85)
	var majin_cols := _get_majin_telegraph_colors(progress)
	var majin_fill: Color = majin_cols[0]
	var majin_border: Color = majin_cols[1]

	match t_type:
		"dash_slam", "charge":
			var target_local := to_local(_active_telegraph["target_pos"] as Vector2)
			var rad: float = _active_telegraph["radius"]
			draw_line(Vector2.ZERO, target_local, border_col, 2.0)
			draw_circle(target_local, rad, fill_col)
			draw_arc(target_local, rad, 0.0, TAU, 28, border_col, 1.5)
		"radial_volley", "royal_attack", "spawn_mini_princes":
			var rad := float(_active_telegraph["radius"]) * (0.6 + progress * 0.6)
			draw_arc(Vector2.ZERO, rad, 0.0, TAU, 28, border_col, 2.0)
		"void_pillars":
			var rad: float = _active_telegraph["radius"]
			for p in _active_telegraph["points"]:
				var lp := to_local(p as Vector2)
				draw_circle(lp, rad * progress, fill_col)
				draw_arc(lp, rad, 0.0, TAU, 24, border_col, 1.5)
		"infinite_clones", "double_clone_ambush":
			var rad: float = _active_telegraph["radius"]
			for p in _active_telegraph["points"]:
				var lp := to_local(p as Vector2)
				draw_circle(lp, rad * progress, majin_fill)
				draw_arc(lp, rad, 0.0, TAU, 24, majin_border, 1.8)
		"musical_note_barrage":
			var rad := float(_active_telegraph["radius"]) * (0.65 + progress * 0.55)
			draw_arc(Vector2.ZERO, rad, 0.0, TAU, 28, majin_border, 2.0)
			for k in range(8):
				var dir := Vector2.from_angle((TAU / 8.0) * float(k))
				draw_line(dir * 12.0, dir * rad, Color(0.30, 0.79, 0.94, 0.75) if k % 2 == 0 else majin_border, 1.8)
		"rhythm_note_spiral":
			var rad := float(_active_telegraph["radius"]) * (0.65 + progress * 0.55)
			draw_arc(Vector2.ZERO, rad, 0.0, TAU, 28, majin_border, 2.2)
			for k in range(6):
				var ang := progress * TAU * 0.5 + (TAU / 6.0) * float(k)
				var dir := Vector2.from_angle(ang)
				draw_line(dir * 10.0, dir * rad, Color(0.30, 0.79, 0.94, 0.85) if k % 2 == 0 else majin_border, 2.0)
		"fun_is_infinite_stare":
			var rad := float(_active_telegraph["radius"])
			draw_circle(Vector2.ZERO, rad * progress, majin_fill)
			draw_arc(Vector2.ZERO, rad, 0.0, TAU, 32, majin_border, 2.2)
			draw_arc(Vector2.ZERO, rad * 0.55, 0.0, TAU, 24, Color(0.30, 0.79, 0.94, 0.75), 1.5)
		"double_vision_swap", "spin_roll":
			var target_local := to_local(_active_telegraph["target_pos"] as Vector2)
			var rad: float = _active_telegraph["radius"]
			draw_line(Vector2.ZERO, target_local, majin_border, 1.8)
			draw_arc(Vector2.ZERO, rad, 0.0, TAU, 24, Color(0.30, 0.79, 0.94, 0.80), 1.8)
			draw_circle(target_local, rad * progress, majin_fill)
			draw_arc(target_local, rad, 0.0, TAU, 24, majin_border, 1.8)
		"sega_screen_flash", "eternal_laugh_ring", "clone_ambush_ring":
			var target_local := to_local(_active_telegraph["target_pos"] as Vector2)
			var rad: float = _active_telegraph["radius"]
			draw_circle(target_local, rad * progress, majin_fill)
			draw_arc(target_local, rad, 0.0, TAU, 28, majin_border, 1.8)
		"sega_flash_double_ring":
			var target_local := to_local(_active_telegraph["target_pos"] as Vector2)
			var rad: float = _active_telegraph["radius"]
			draw_circle(target_local, rad * progress, majin_fill)
			draw_arc(target_local, rad, 0.0, TAU, 32, majin_border, 2.0)
			draw_arc(target_local, rad * 0.52, 0.0, TAU, 24, Color(0.30, 0.79, 0.94, 0.90), 1.8)
		"sonic_cd_warp", "encore_laser_cross", "clone_choir_barrage":
			var rad := float(_active_telegraph["radius"]) * (0.65 + progress * 0.55)
			draw_arc(Vector2.ZERO, rad, 0.0, TAU, 28, majin_border, 2.0)


func _exit_tree() -> void:
	_cleanup_majin_fx()
	Engine.time_scale = 1.0
	GameState.controls_reversed = false
