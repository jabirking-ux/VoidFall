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
var _anim_timer: float = 0.0
var _anim_frame: int = 0
var _troop_timer: float = 20.0


func setup(id: int, cfg: Dictionary, spawn_pos: Vector2, p_player: PlayerController, p_enemy_mgr: Node, hp_mult: float = 1.0) -> void:
	add_to_group("bosses")
	sim_id = id
	position = spawn_pos
	player = p_player
	enemy_manager = p_enemy_mgr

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

	var sprite_base := str(cfg.get("sprite", "res://assets/svg/bosses/" + boss_id))
	if ResourceLoader.exists("res://assets/svg/bosses/" + boss_id + "_idle_0.svg"):
		sprite_base = "res://assets/svg/bosses/" + boss_id
	var fallback_col := Color(0.616, 0.306, 0.867) if boss_id == "void_harbinger" else Color(0.969, 0.145, 0.306)
	_textures.clear()
	for suffix in ["_idle_0.svg", "_walk_0.svg", "_walk_1.svg", "_walk_2.svg", "_walk_3.svg", "_walk_4.svg", "_walk_5.svg", "_walk_6.svg", "_walk_7.svg", "_attack_0.svg"]:
		var path: String = sprite_base + str(suffix)
		if FileAccess.file_exists(path):
			var bytes := FileAccess.get_file_as_bytes(path)
			if not bytes.is_empty():
				var img := Image.new()
				if img.load_svg_from_buffer(bytes, 0.5) == OK:
					_textures.append(ImageTexture.create_from_image(img))
					continue
		if ResourceLoader.exists(path):
			_textures.append(SimBridge.load_texture_or_fallback(path, Vector2i(48, 48), fallback_col))
	if _textures.is_empty():
		var base_path := sprite_base + ".svg"
		if FileAccess.file_exists(base_path):
			var bytes := FileAccess.get_file_as_bytes(base_path)
			if not bytes.is_empty():
				var img := Image.new()
				if img.load_svg_from_buffer(bytes, 0.5) == OK:
					_textures.append(ImageTexture.create_from_image(img))
		if _textures.is_empty():
			_textures.append(SimBridge.load_texture_or_fallback(base_path, Vector2i(48, 48), fallback_col))

	if sprite and not _textures.is_empty():
		sprite.texture = _textures[0]
	if boss_id != "majin_sonic" and Engine.is_editor_hint() == false and has_node("/root/AudioManager"):
		get_node("/root/AudioManager").start_ambient_music("boss")

	AudioManager.play_sfx("boss_spawn")
	GameState.boss_spawned.emit(boss_name, max_hp)
	GameState.boss_hp_changed.emit(hp, max_hp)
	if boss_id == "h4ck3r":
		_spawn_ally_prince()
		_spawn_hacker_aura()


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

	_update_visuals(delta)

	if _block_timer > 0.0:
		_block_timer = maxf(0.0, _block_timer - delta)
		queue_redraw()

	if phase == 2:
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
	if _attack_timer <= 0.0:
		_start_next_telegraph()


func _clamp_pos() -> void:
	position.x = clampf(position.x, radius + 12.0, ARENA_SIZE - radius - 12.0)
	position.y = clampf(position.y, radius + 12.0, ARENA_SIZE - radius - 12.0)


func _start_next_telegraph() -> void:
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
				patterns = ["kernel_panic", "alt_f4_fakeout", "firewall_breach", "corrupt_blink", "glitch_teleport", "reverse_controls", "lag_spike", "spawn_ban_gems", "hack_barrage", "summon_all_kind"]
			else:
				patterns = ["reverse_controls", "lag_spike", "hitbox_desync", "memory_leak", "firewall_breach", "alt_f4_fakeout", "spawn_ban_gems", "packet_loss", "corrupt_blink", "glitch_teleport", "hack_barrage", "summon_all_kind", "block"]
		_:
			if phase == 2:
				patterns.append("void_pillars")

	var pattern: String = patterns[_attack_pattern_idx % patterns.size()]
	_attack_pattern_idx += 1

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


func _summon_boss_troops(count: int) -> void:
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
		_:
			return "res://assets/svg/effects/boss_roar.svg"


func _update_visuals(delta: float) -> void:
	if _hit_flash_timer > 0.0:
		_hit_flash_timer = maxf(0.0, _hit_flash_timer - delta)
		if _hit_flash_timer <= 0.0 and sprite:
			sprite.modulate = Color(1.0, 0.25, 0.35, 1.0) if phase >= 3 else (Color(1.0, 0.65, 0.65, 1.0) if phase == 2 else Color.WHITE)

	if sprite and _textures.size() > 1:
		_anim_timer += delta
		if _anim_timer >= 0.25:
			_anim_timer = 0.0
			_anim_frame = (_anim_frame + 1) % _textures.size()
			sprite.texture = _textures[_anim_frame]


func _draw() -> void:
	if _block_timer > 0.0:
		draw_arc(Vector2.ZERO, radius + 8.0, 0.0, TAU, 28, Color(0.98, 0.84, 0.28, 0.85), 2.5)
	if _active_telegraph.is_empty():
		return
	var t_type: String = _active_telegraph["type"]
	var progress := 1.0 - clampf(float(_active_telegraph["timer"]) / float(_active_telegraph["max_timer"]), 0.0, 1.0)
	var fill_col := Color(0.969, 0.145, 0.306, 0.18 + progress * 0.28)
	var border_col := Color(0.969, 0.145, 0.306, 0.85)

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


func _exit_tree() -> void:
	Engine.time_scale = 1.0
	GameState.controls_reversed = false
