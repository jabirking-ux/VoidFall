class_name EnemyManager
extends Node2D
## Object-pooled enemy & boss manager integrated with SimBridge.

signal enemy_damaged(pos: Vector2, amount: float, is_crit: bool)
signal enemy_killed(pos: Vector2, xp_value: int)

const MAX_ENEMIES := 150
const MAX_ENEMY_PROJECTILES := 120
const ARENA_SIZE := 1600.0

var sim_bridge: SimBridge = null
var player: PlayerController = null
var pickup_manager: PickupManager = null
var weapon_manager: Node = null

var _enemy_scene: PackedScene = preload("res://scenes/enemies/enemy_base.tscn")
var _boss_scene: PackedScene = preload("res://scenes/enemies/boss_base.tscn")
var _origin_x_script: Script = preload("res://scripts/enemies/origin_x_controller.gd")

var _pool: Array[EnemyUnit] = []
var _active_by_id: Dictionary = {} # sim_id -> EnemyUnit
var _bosses_by_id: Dictionary = {} # sim_id -> BossController
var _next_sim_id: int = 1
var _textures_cache: Dictionary = {} # enemy_id -> Array[Texture2D]

var _wave_timer: float = 0.0
var _spawned_bosses: Dictionary = {} # trigger_key -> bool

# Enemy projectile pool
var _enemy_projs: Array[Dictionary] = []
var _enemy_proj_tex: Texture2D


func clear_texture_cache() -> void:
	_textures_cache.clear()


func _exit_tree() -> void:
	clear_texture_cache()


func _ready() -> void:
	_preload_enemy_textures()
	_enemy_proj_tex = SimBridge.load_texture_or_fallback(
		"res://assets/svg/projectiles/enemy_rift_proj.svg",
		Vector2i(12, 12),
		Color(0.969, 0.145, 0.306)
	)

	for _i in range(MAX_ENEMIES):
		var unit: EnemyUnit = _enemy_scene.instantiate()
		unit.visible = false
		add_child(unit)
		_pool.append(unit)

	for _i in range(MAX_ENEMY_PROJECTILES):
		var sp := Sprite2D.new()
		sp.texture = _enemy_proj_tex
		sp.visible = false
		add_child(sp)
		_enemy_projs.append({
			"active": false,
			"pos": Vector2.ZERO,
			"vel": Vector2.ZERO,
			"damage": 10.0,
			"life": 0.0,
			"sprite": sp
		})


func _preload_enemy_textures() -> void:
	var fallback_colors := {
		"void_mite": Color(0.616, 0.306, 0.867),
		"shadow_stalker": Color(0.361, 0.153, 0.600),
		"obsidian_golem": Color(0.333, 0.357, 0.439),
		"rift_spitter": Color(0.969, 0.145, 0.306),
		"volatile_husk": Color(1.0, 0.482, 0.0),
		"aegis_construct": Color(0.298, 0.788, 0.941),
		"cult_acolyte": Color(0.878, 0.667, 1.0),
		"dread_knight": Color(0.643, 0.086, 0.137)
	}
	for eid in DataRegistry.enemies.keys():
		var cfg: Dictionary = DataRegistry.enemies[eid]
		var sprite_base: String = str(cfg.get("sprite", ""))
		var rad := int(cfg.get("radius", 8))
		var sz := Vector2i(16, 16) if rad <= 7 else (Vector2i(24, 24) if rad <= 10 else Vector2i(32, 32))
		var col: Color = fallback_colors.get(eid, Color(0.616, 0.306, 0.867))
		var arr: Array[Texture2D] = []
		for suffix in ["_idle_0.svg", "_walk_0.svg", "_walk_1.svg", "_walk_2.svg", "_walk_3.svg", "_walk_4.svg", "_walk_5.svg", "_walk_6.svg", "_walk_7.svg"]:
			var path: String = sprite_base + str(suffix)
			if ResourceLoader.exists(path):
				arr.append(SimBridge.load_texture_or_fallback(path, sz, col))
		if arr.is_empty():
			arr.append(SimBridge.load_texture_or_fallback(sprite_base + ".svg", sz, col))
		_textures_cache[eid] = arr


var _secret_spawn_delay: float = -1.0
var _pending_secret_boss: String = ""
var _pending_hacker_level_prompts: int = 0


func _physics_process(delta: float) -> void:
	if not GameState.is_run_active or sim_bridge == null or player == null:
		return
	if GameState.secret_boss_id != "":
		_pending_secret_boss = GameState.secret_boss_id
		GameState.secret_boss_id = ""
		GameState.is_hacker_fight = (_pending_secret_boss == "h4ck3r")
		if GameState.is_hacker_fight:
			_pending_hacker_level_prompts = 9
		_secret_spawn_delay = 0.25
	if _pending_hacker_level_prompts > 0:
		_pending_hacker_level_prompts -= 1
		GameState.add_xp(GameState.next_xp_threshold)
		return
	if _secret_spawn_delay > 0.0:
		_secret_spawn_delay -= delta
		if _secret_spawn_delay <= 0.0 and _pending_secret_boss != "":
			var sb := _pending_secret_boss
			_pending_secret_boss = ""
			spawn_boss(sb, 1.0)

	_step_wave_director(delta)
	_step_sim_enemies(delta)
	_step_enemy_behaviors(delta)
	_step_enemy_projectiles(delta)


var _chest_timer: float = randf_range(60.0, 180.0)


func _is_royal_duel_active() -> bool:
	for b in _bosses_by_id.values():
		if not b.is_dead and b.boss_id in ["the_prince", "the_king", "h4ck3r"]:
			return true
	return false


func _step_wave_director(delta: float) -> void:
	if GameState.simulation_no_autospawn or _is_royal_duel_active():
		return
	_chest_timer -= delta
	if _chest_timer <= 0.0 and pickup_manager:
		_chest_timer = randf_range(60.0, 180.0)
		if randf() < 0.65:
			var c_ang := randf() * TAU
			var c_pos := player.global_position + Vector2.from_angle(c_ang) * randf_range(140.0, 220.0)
			c_pos.x = clampf(c_pos.x, 32.0, ARENA_SIZE - 32.0)
			c_pos.y = clampf(c_pos.y, 32.0, ARENA_SIZE - 32.0)
			pickup_manager.spawn_pickup("chest", c_pos, 25)
	_wave_timer -= delta
	if _wave_timer > 0.0:
		return
	_wave_timer = 0.85

	var wave := sim_bridge.evaluate_wave(GameState.run_elapsed, _active_by_id.size(), MAX_ENEMIES)
	var spawn_count := int(wave.get("spawn_count", 0))
	var elite_chance := float(wave.get("elite_chance", 0.0))
	var hp_mult := float(wave.get("hp_mult", 1.0))
	var speed_mult := float(wave.get("speed_mult", 1.0))
	var boss_trigger := str(wave.get("boss_trigger", ""))

	if boss_trigger != "" and not _spawned_bosses.has(boss_trigger):
		_spawned_bosses[boss_trigger] = true
		var stage_cfg: Dictionary = DataRegistry.stages.get(GameState.selected_stage_id, {})
		var major_boss_id := str(stage_cfg.get("boss_id", "archon_of_ashes"))
		var boss_id := major_boss_id if boss_trigger == "archon_of_ashes" else "void_harbinger"
		spawn_boss(boss_id, hp_mult)

	var stage_diff := _get_stage_difficulty()
	var effective_spawn_count := spawn_count
	if GameState.selected_stage_id == "the_kingdom":
		var kingdom_ramp := lerpf(0.25, 0.75, clampf(GameState.run_elapsed / 360.0, 0.0, 1.0))
		effective_spawn_count = maxi(1, int(ceil(float(spawn_count) * kingdom_ramp)))
	for _i in range(effective_spawn_count):
		var eid := _pick_enemy_for_time(GameState.run_elapsed, elite_chance)
		var pos := _pick_spawn_position_around_player()
		spawn_enemy(eid, pos, hp_mult * stage_diff.x, speed_mult * stage_diff.y)


func _get_stage_difficulty() -> Vector2:
	match GameState.selected_stage_id:
		"forgotten_forest":
			return Vector2(0.95, 0.94)
		"ancient_ruins":
			return Vector2(1.05, 0.98)
		"volcanic_wasteland":
			return Vector2(1.12, 1.00)
		"frozen_ruins":
			return Vector2(1.16, 1.02)
		"corrupted_temple":
			return Vector2(1.20, 1.04)
		"the_kingdom":
			return Vector2(1.08, 0.99)
		_:
			return Vector2(1.0, 1.0)


func _pick_enemy_for_time(elapsed: float, elite_chance: float) -> String:
	if randf() < elite_chance:
		match GameState.selected_stage_id:
			"the_kingdom":
				return "castle_deflector"
			"ancient_ruins", "frozen_ruins":
				return "aegis_construct"
			"volcanic_wasteland", "forgotten_forest":
				return "obsidian_golem"
			_:
				return "dread_knight"

	var pool_ids: Array[String] = []
	match GameState.selected_stage_id:
		"the_kingdom":
			pool_ids = ["castle_warrior", "castle_archer"]
			if elapsed >= 30.0:
				pool_ids.append("castle_deflector")
			if elapsed >= 120.0:
				pool_ids.append("dread_knight")
		"ancient_ruins":
			pool_ids = ["aegis_construct", "cult_acolyte"]
			if elapsed >= 30.0:
				pool_ids.append("obsidian_golem")
			if elapsed >= 60.0:
				pool_ids.append("rift_spitter")
		"volcanic_wasteland":
			pool_ids = ["volatile_husk", "obsidian_golem"]
			if elapsed >= 30.0:
				pool_ids.append("rift_spitter")
			if elapsed >= 90.0:
				pool_ids.append("dread_knight")
		"frozen_ruins":
			pool_ids = ["shadow_stalker", "aegis_construct"]
			if elapsed >= 30.0:
				pool_ids.append("cult_acolyte")
			if elapsed >= 60.0:
				pool_ids.append("obsidian_golem")
		"corrupted_temple":
			pool_ids = ["cult_acolyte", "volatile_husk"]
			if elapsed >= 30.0:
				pool_ids.append("rift_spitter")
			if elapsed >= 60.0:
				pool_ids.append("aegis_construct")
			if elapsed >= 120.0:
				pool_ids.append("dread_knight")
		_:
			# forgotten_forest / default
			pool_ids = ["void_mite", "shadow_stalker"]
			if elapsed >= 30.0:
				pool_ids.append("rift_spitter")
			if elapsed >= 60.0:
				pool_ids.append("obsidian_golem")

	return pool_ids[randi() % pool_ids.size()]


func _pick_spawn_position_around_player() -> Vector2:
	var ang := randf() * TAU
	var dist := randf_range(260.0, 320.0)
	var pos := player.global_position + Vector2(cos(ang), sin(ang)) * dist
	pos.x = clampf(pos.x, 24.0, ARENA_SIZE - 24.0)
	pos.y = clampf(pos.y, 24.0, ARENA_SIZE - 24.0)
	return pos


func spawn_enemy(enemy_id: String, pos: Vector2, hp_mult: float = 1.0, speed_mult: float = 1.0) -> EnemyUnit:
	var cfg: Dictionary = DataRegistry.enemies.get(enemy_id, {})
	if cfg.is_empty():
		return null

	var unit: EnemyUnit = null
	for candidate in _pool:
		if not candidate.active:
			unit = candidate
			break
	if unit == null:
		return null

	var sim_id := _next_sim_id
	_next_sim_id += 1
	var texs: Array[Texture2D] = _textures_cache.get(enemy_id, [])
	unit.activate(sim_id, pos, cfg, hp_mult, speed_mult, texs)
	var dmg_mult := 0.80 * (1.0 + 0.05 * floorf(GameState.run_elapsed / 60.0))
	unit.damage *= dmg_mult
	_active_by_id[sim_id] = unit

	sim_bridge.spawn_enemy(
		sim_id,
		pos.x,
		pos.y,
		unit.current_speed,
		unit.radius,
		unit.hp,
		unit.armor,
		unit.ai_type
	)
	return unit


func spawn_boss(boss_id: String, hp_mult: float = 1.0) -> void:
	var cfg: Dictionary = DataRegistry.enemies.get(boss_id, {})
	if cfg.is_empty() and boss_id == "h4ck3r":
		cfg = {"id": "h4ck3r", "name": "H4ck3r", "hp": 19000.0, "speed": 82.0, "damage": 58.0, "armor": 8.0, "radius": 22.0, "xp_value": 500, "sprite": "res://assets/svg/bosses/h4ck3r"}
	elif cfg.is_empty() and boss_id == "majin_sonic":
		cfg = {"id": "majin_sonic", "name": "Majin Sonic", "hp": 13500.0, "speed": 78.0, "damage": 36.0, "armor": 5.0, "radius": 22.0, "xp_value": 250, "sprite": "res://assets/svg/enemies/majin_sonic"}
	elif cfg.is_empty() and boss_id == "origin_x_majin":
		cfg = {"id": "origin_x_majin", "name": "Origin X Majin", "hp": 16000.0, "speed": 80.0, "damage": 34.0, "armor": 5.0, "radius": 22.0, "xp_value": 350, "sprite": "res://assets/svg/enemies/majin_origin_x"}
	if cfg.is_empty():
		return
	if boss_id == "h4ck3r" and player != null:
		player.max_hp = 700.0
		player.heal(700.0)
	var boss_node: Node = _boss_scene.instantiate()
	if boss_id == "origin_x_majin":
		boss_node.set_script(_origin_x_script)
	var boss: BossController = boss_node as BossController
	add_child(boss)

	var sim_id := _next_sim_id
	_next_sim_id += 1
	var spawn_pos := _pick_spawn_position_around_player()
	boss.setup(sim_id, cfg, spawn_pos, player, self, hp_mult)
	boss.boss_killed.connect(_on_boss_killed.bind(sim_id))
	_bosses_by_id[sim_id] = boss

	# Register boss in SimBridge with speed 0 so player projectiles/queries can target it
	sim_bridge.spawn_enemy(sim_id, spawn_pos.x, spawn_pos.y, 0.0, boss.radius, boss.hp, boss.armor, 6)


func _on_boss_killed(boss_id: String, pos: Vector2, xp_val: int, sim_id: int) -> void:
	_bosses_by_id.erase(sim_id)
	sim_bridge.remove_enemy(sim_id)
	GameState.run_kills += 1
	if pickup_manager:
		pickup_manager.spawn_xp(pos, xp_val)
		pickup_manager.spawn_pickup("void_shard", pos + Vector2(12, 0), 15)
		pickup_manager.spawn_pickup("health_orb", pos - Vector2(12, 0), 25)

	if boss_id == "the_prince":
		if pickup_manager:
			pickup_manager.spawn_pickup("full_heal_boost", pos, 100)
			pickup_manager.spawn_pickup("chest", pos + Vector2(20, 0), 25)
		GameState.boss_defeated.emit("THE PRINCE FALLS — 100% HEALTH BOOST! THE KING DESCENDS...")
		get_tree().create_timer(1.5).timeout.connect(func() -> void:
			if not GameState.is_run_active:
				return
			spawn_boss("the_king", 1.0)
			if ResourceLoader.exists("res://assets/svg/effects/king_crush_shockwave.svg"):
				var ring := Sprite2D.new()
				ring.texture = load("res://assets/svg/effects/king_crush_shockwave.svg")
				var bosses_list := _bosses_by_id.values()
				ring.position = bosses_list.back().position if not bosses_list.is_empty() else (player.global_position if player else Vector2.ZERO)
				ring.scale = Vector2(0.5, 0.5)
				ring.z_index = 4
				add_child(ring)
				var rtw := ring.create_tween()
				rtw.set_parallel(true)
				rtw.tween_property(ring, "scale", Vector2(4.2, 4.2), 0.55).set_ease(Tween.EASE_OUT)
				rtw.tween_property(ring, "modulate:a", 0.0, 0.55)
				rtw.chain().tween_callback(ring.queue_free)
			GameState.trigger_hitstop(0.030)
			if player:
				player.trigger_screen_shake(9.0)
			if has_node("/root/AudioManager"):
				get_node("/root/AudioManager").play_sfx("boss_spawn")
		)
		return

	if boss_id in ["archon_of_ashes", "the_king", "h4ck3r", "majin_sonic", "origin_x_majin"]:
		var extra := {}
		if weapon_manager and weapon_manager.has_method("get_summary_data"):
			extra = weapon_manager.get_summary_data()
		GameState.finish_run(true, extra)
	elif not GameState.is_majin_stage() and _bosses_by_id.is_empty() and has_node("/root/AudioManager"):
		get_node("/root/AudioManager").start_ambient_music(GameState.selected_stage_id)


func _step_sim_enemies(delta: float) -> void:
	var ppos := player.global_position

	# Keep boss positions synced in SimBridge
	for b_id in _bosses_by_id.keys():
		var b: BossController = _bosses_by_id[b_id]
		if not b.is_dead:
			sim_bridge.spawn_enemy(b_id, b.position.x, b.position.y, 0.0, b.radius, b.hp, b.armor, 6)

	var packed := sim_bridge.step_enemies(delta, ppos.x, ppos.y)
	var count := packed.size() / 4
	for i in range(count):
		var base := i * 4
		var sim_id := int(packed[base])
		var ex := packed[base + 1]
		var ey := packed[base + 2]
		var fx := packed[base + 3]

		if _active_by_id.has(sim_id):
			var u: EnemyUnit = _active_by_id[sim_id]
			if not GameState.is_hacker_fight and _is_royal_duel_active() and u.archetype_id != "mini_prince":
				var away := (u.position - ppos)
				var away_dir := away.normalized() if away.length_squared() > 1.0 else Vector2.RIGHT
				u.position += away_dir * 160.0 * delta
				u.facing_x = away_dir.x
				u.step_visuals(delta)
				if u.position.distance_to(ppos) > 360.0:
					u.deactivate()
					sim_bridge.remove_enemy(sim_id)
					_active_by_id.erase(sim_id)
				else:
					sim_bridge.spawn_enemy(sim_id, u.position.x, u.position.y, 0.0, u.radius, u.hp, u.armor, u.ai_type)
			else:
				u.position = Vector2(ex, ey)
				u.facing_x = fx
				u.step_visuals(delta)

			if u.position.distance_to(ppos) <= u.radius + 7.0:
				player.take_damage(u.damage)


func _step_enemy_behaviors(delta: float) -> void:
	var ppos := player.global_position
	var to_kill: Array[int] = []

	for sim_id in _active_by_id.keys():
		var u: EnemyUnit = _active_by_id[sim_id]
		if not u.active:
			continue

		# Status ticks
		var speed_dirty := false
		if u.slow_timer > 0.0:
			u.slow_timer = maxf(0.0, u.slow_timer - delta)
			if u.slow_timer <= 0.0:
				u.slow_factor = 1.0
				speed_dirty = true
		if u.stun_timer > 0.0:
			u.stun_timer = maxf(0.0, u.stun_timer - delta)
			speed_dirty = true
		if u.bleed_timer > 0.0:
			u.bleed_timer = maxf(0.0, u.bleed_timer - delta)
			u.hp -= u.bleed_dps * delta
			if u.hp <= 0.0:
				to_kill.append(sim_id)
				continue

		if speed_dirty:
			sim_bridge.set_enemy_ai_state(sim_id, u.ai_type, u.get_effective_speed())

		if u.stun_timer > 0.0:
			continue

		u.action_timer -= delta
		if u.action_timer > 0.0:
			continue

		match u.archetype_id:
			"rift_spitter", "castle_archer":
				var is_archer := (u.archetype_id == "castle_archer")
				u.action_timer = 2.5 if is_archer else 2.8
				var dist := u.position.distance_to(ppos)
				if dist <= (200.0 if is_archer else 180.0) and dist > 16.0:
					var dir := (ppos - u.position).normalized()
					if randf() < 0.12:
						var miss_sign := 1.0 if randf() < 0.5 else -1.0
						dir = dir.rotated(deg_to_rad(randf_range(22.0, 42.0) * miss_sign))
					var proj_tex := "res://assets/svg/projectiles/medieval_arrow.svg" if is_archer else ""
					spawn_enemy_projectile(u.position, dir * (145.0 if is_archer else 118.0), u.damage, proj_tex)
			"castle_deflector":
				u.action_timer = 3.5
				u.armor = maxf(u.armor, 8.0)
			"cult_acolyte":
				u.action_timer = 5.5
				for _m in range(2):
					var offset := Vector2(randf_range(-18.0, 18.0), randf_range(-18.0, 18.0))
					spawn_enemy("void_mite", u.position + offset, 1.0, 1.0)
			"castle_warrior":
				u.action_timer = 2.8
				sim_bridge.set_enemy_ai_state(sim_id, u.ai_type, u.get_effective_speed() * 1.55)
			"mini_prince":
				u.action_timer = 2.6
				sim_bridge.set_enemy_ai_state(sim_id, u.ai_type, u.get_effective_speed() * 1.60)
			"dread_knight":
				u.action_timer = 3.2
				sim_bridge.set_enemy_ai_state(sim_id, u.ai_type, u.get_effective_speed() * 1.65)
			_:
				u.action_timer = 3.0

	for sim_id in to_kill:
		_kill_enemy(sim_id)


func spawn_enemy_projectile(pos: Vector2, vel: Vector2, dmg: float, tex_path: String = "") -> void:
	for p in _enemy_projs:
		if not bool(p["active"]):
			p["active"] = true
			p["pos"] = pos
			p["vel"] = vel
			p["damage"] = dmg
			p["life"] = 3.2
			var sp: Sprite2D = p["sprite"]
			if tex_path != "":
				sp.texture = SimBridge.load_texture_or_fallback(tex_path, Vector2i(16, 16), Color(0.969, 0.145, 0.306))
			else:
				sp.texture = _enemy_proj_tex
			sp.rotation = vel.angle()
			sp.position = pos
			sp.visible = true
			return


func _step_enemy_projectiles(delta: float) -> void:
	var ppos := player.global_position
	for p in _enemy_projs:
		if not bool(p["active"]):
			continue
		p["life"] = float(p["life"]) - delta
		var pos: Vector2 = p["pos"] + (p["vel"] as Vector2) * delta
		p["pos"] = pos
		var sp: Sprite2D = p["sprite"]
		sp.position = pos

		if float(p["life"]) <= 0.0 or pos.x < 0.0 or pos.x > ARENA_SIZE or pos.y < 0.0 or pos.y > ARENA_SIZE:
			p["active"] = false
			sp.visible = false
			continue

		if pos.distance_to(ppos) <= 9.0:
			p["active"] = false
			sp.visible = false
			player.take_damage(float(p["damage"]))


func has_enemy(sim_id: int) -> bool:
	return _active_by_id.has(sim_id) or _bosses_by_id.has(sim_id)


func get_enemy_pos(sim_id: int) -> Vector2:
	if _active_by_id.has(sim_id):
		return (_active_by_id[sim_id] as EnemyUnit).position
	if _bosses_by_id.has(sim_id):
		return (_bosses_by_id[sim_id] as BossController).position
	return Vector2.ZERO


func damage_enemy(sim_id: int, base_damage: float, crit_chance: float, source_pos: Vector2, knockback: float = 0.0, status: Dictionary = {}) -> Dictionary:
	if _bosses_by_id.has(sim_id):
		var boss: BossController = _bosses_by_id[sim_id]
		var res := sim_bridge.compute_damage(base_damage, crit_chance, 1.75, boss.armor, false, false)
		var dmg := float(res.get("damage", base_damage))
		var is_crit := bool(res.get("is_crit", false))
		GameState.run_damage_dealt += dmg
		boss.take_damage(dmg)
		enemy_damaged.emit(boss.position, dmg, is_crit)
		return {"damage": dmg, "is_crit": is_crit, "killed": boss.is_dead}

	if not _active_by_id.has(sim_id):
		return {"damage": 0.0, "is_crit": false, "killed": false}

	var u: EnemyUnit = _active_by_id[sim_id]
	var hit_dir := (u.position - source_pos)
	var hit_from_front := false
	if u.is_shielded and hit_dir.length_squared() > 0.01:
		# Enemy faces toward player (facing_x); hit from front if source is in front of enemy
		hit_from_front = ((source_pos.x - u.position.x) * u.facing_x) > 0.0

	var res := sim_bridge.compute_damage(base_damage, crit_chance, 1.75, u.get_effective_armor(), u.is_shielded, hit_from_front)
	var dmg := float(res.get("damage", base_damage))
	var is_crit := bool(res.get("is_crit", false))

	u.hp -= dmg
	u.trigger_hit_flash()
	if is_crit and dmg >= 35.0:
		GameState.trigger_hitstop(0.020)
	GameState.run_damage_dealt += dmg
	enemy_damaged.emit(u.position, dmg, is_crit)

	if not status.is_empty():
		u.apply_status(str(status.get("type", "")), float(status.get("duration", 1.5)), float(status.get("potency", 0.0)))
		if str(status.get("type", "")) in ["slow", "stun"]:
			sim_bridge.set_enemy_ai_state(sim_id, u.ai_type, u.get_effective_speed())

	if knockback > 0.0 and hit_dir.length_squared() > 0.01:
		var pushed := u.position + hit_dir.normalized() * minf(knockback * 0.15, 16.0)
		pushed.x = clampf(pushed.x, 16.0, ARENA_SIZE - 16.0)
		pushed.y = clampf(pushed.y, 16.0, ARENA_SIZE - 16.0)
		u.position = pushed
		sim_bridge.spawn_enemy(sim_id, pushed.x, pushed.y, u.get_effective_speed(), u.radius, u.hp, u.armor, u.ai_type)

	if u.hp <= 0.0:
		_kill_enemy(sim_id)
		return {"damage": dmg, "is_crit": is_crit, "killed": true}

	return {"damage": dmg, "is_crit": is_crit, "killed": false}


func damage_enemies_in_radius(center: Vector2, radius: float, base_damage: float, crit_chance: float, knockback: float = 0.0, stun_dur: float = 0.0) -> void:
	var ids := sim_bridge.query_enemies_in_radius(center.x, center.y, radius)
	var status := {"type": "stun", "duration": stun_dur, "potency": 1.0} if stun_dur > 0.0 else {}
	for id in ids:
		damage_enemy(int(id), base_damage, crit_chance, center, knockback, status)


func _kill_enemy(sim_id: int) -> void:
	if not _active_by_id.has(sim_id):
		return
	var u: EnemyUnit = _active_by_id[sim_id]
	var pos := u.position
	var xp := u.xp_value
	var arch_id := u.archetype_id
	var exp_dmg := u.damage

	_active_by_id.erase(sim_id)
	sim_bridge.remove_enemy(sim_id)
	u.deactivate()

	GameState.run_kills += 1
	player.on_enemy_killed()
	enemy_killed.emit(pos, xp)
	_spawn_death_burst(pos)

	if arch_id == "volatile_husk":
		AudioManager.play_sfx("explosion")
		if player.global_position.distance_to(pos) <= 32.0:
			player.take_damage(exp_dmg)
		var nearby := sim_bridge.query_enemies_in_radius(pos.x, pos.y, 36.0)
		for nid in nearby:
			if int(nid) != sim_id:
				damage_enemy(int(nid), 24.0, 0.0, pos)

	if pickup_manager:
		pickup_manager.spawn_xp(pos, xp)
		var drop_roll := randf()
		if drop_roll < 0.035:
			pickup_manager.spawn_pickup("health_orb", pos + Vector2(6, 0), 15)
		elif drop_roll < 0.09:
			pickup_manager.spawn_pickup("void_shard", pos - Vector2(6, 0), randi_range(1, 3))


func _spawn_death_burst(pos: Vector2) -> void:
	if DisplayServer.get_name() == "headless":
		return
	var p := CPUParticles2D.new()
	p.position = pos
	p.emitting = true
	p.one_shot = true
	p.explosiveness = 1.0
	p.amount = 8
	p.lifetime = 0.28
	p.spread = 180.0
	p.initial_velocity_min = 28.0
	p.initial_velocity_max = 65.0
	p.scale_amount_min = 2.0
	p.scale_amount_max = 3.0
	p.color = Color(0.878, 0.667, 1.0, 0.95)
	add_child(p)
	get_tree().create_timer(0.35).timeout.connect(func() -> void:
		if is_instance_valid(p):
			p.queue_free()
	)
