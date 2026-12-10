class_name WeaponManager
extends Node2D
## Manages equipped weapons, evolutions, passives, auto-firing, projectile rendering,
## AoE/melee/chain/orbital/turret VFX, and floating damage numbers.

const MAX_WEAPONS := 6
const MAX_PASSIVES := 6
const MAX_DAMAGE_LABELS := 48

var sim_bridge: SimBridge = null
var player: PlayerController = null
var enemy_manager: EnemyManager = null

var weapons: Array[WeaponInstance] = []
var passives: Dictionary = {} # passive_id -> level

var _next_proj_id: int = 1
var _proj_meta: Dictionary = {} # proj_id -> {weapon_id, damage, is_split, sprite}
var _proj_textures: Dictionary = {}
var _slash_tex: Texture2D = null

# Active VFX / Summons
var _melee_arcs: Array[Dictionary] = []
var _chain_lines: Array[Dictionary] = []
var _aoe_zones: Array[Dictionary] = []
var _frost_rings: Array[Dictionary] = []
var _turrets: Array[Dictionary] = []
var _orbitals: Dictionary = {} # weapon_id -> {angle, sprites: Array[Sprite2D], hit_cd: Dictionary}

# Floating damage number pool
var _dmg_labels: Array[Dictionary] = []


func _ready() -> void:
	_preload_projectile_textures()
	for _i in range(MAX_DAMAGE_LABELS):
		var lbl := Label.new()
		lbl.visible = false
		lbl.z_index = 20
		lbl.add_theme_font_size_override("font_size", 8)
		add_child(lbl)
		_dmg_labels.append({"active": false, "life": 0.0, "vel": Vector2.ZERO, "label": lbl})


func _preload_projectile_textures() -> void:
	var defs := {
		"astral_bolt": ["res://assets/svg/projectiles/astral_bolt_proj.svg", Color(0.298, 0.788, 0.941)],
		"starfall_barrage": ["res://assets/svg/projectiles/astral_bolt_proj.svg", Color(0.792, 0.941, 0.973)],
		"crimson_lance": ["res://assets/svg/projectiles/crimson_lance_proj.svg", Color(0.969, 0.145, 0.306)],
		"void_turret": ["res://assets/svg/projectiles/void_turret_proj.svg", Color(0.616, 0.306, 0.867)],
		"orbiting_sigils": ["res://assets/svg/weapons/orbiting_sigils.svg", Color(0.298, 0.788, 0.941)],
		"abyssal_halo": ["res://assets/svg/weapons/abyssal_halo.svg", Color(1.0, 0.482, 0.0)],
		"plague_flask": ["res://assets/svg/projectiles/plague_flask_proj.svg", Color(0.392, 0.875, 0.420)],
		"void_revolver": ["res://assets/svg/projectiles/crimson_lance_proj.svg", Color(0.757, 0.482, 0.988)],
		"photon_shotgun": ["res://assets/svg/projectiles/astral_bolt_proj.svg", Color(0.957, 0.875, 0.392)]
	}
	for k in defs.keys():
		_proj_textures[k] = SimBridge.load_texture_or_fallback(defs[k][0], Vector2i(12, 12), defs[k][1])
	_slash_tex = SimBridge.load_texture_or_fallback("res://assets/svg/effects/void_slash.svg", Vector2i(24, 24), Color(0.616, 0.306, 0.867))


func initialize_starting_weapon(char_id: String) -> void:
	var cfg: Dictionary = DataRegistry.characters.get(char_id, {})
	var start_w := str(cfg.get("starting_weapon", "void_cleave"))
	add_or_level_weapon(start_w)


func add_or_level_weapon(weapon_id: String) -> void:
	for w in weapons:
		if w.id == weapon_id:
			if w.can_level_up():
				w.level += 1
				GameState.inventory_changed.emit()
			return
	if weapons.size() >= MAX_WEAPONS:
		return
	var cfg: Dictionary = DataRegistry.weapons.get(weapon_id, {})
	if cfg.is_empty():
		return
	weapons.append(WeaponInstance.new(weapon_id, cfg, false))
	GameState.inventory_changed.emit()


func evolve_weapon(evolution_id: String) -> void:
	var evo_cfg: Dictionary = DataRegistry.evolutions.get(evolution_id, {})
	if evo_cfg.is_empty():
		return
	var source_id := str(evo_cfg.get("source_weapon", ""))
	for i in range(weapons.size()):
		if weapons[i].id == source_id:
			_clear_orbital(source_id)
			weapons[i] = WeaponInstance.new(evolution_id, evo_cfg, true)
			SaveManager.unlock_achievement("weapon_evolved")
			if player and player.has_method("trigger_screen_shake"):
				player.trigger_screen_shake(0.8, 0.08)
			GameState.inventory_changed.emit()
			return


func add_or_level_passive(passive_id: String) -> void:
	if passives.has(passive_id):
		var cfg: Dictionary = DataRegistry.passives.get(passive_id, {})
		var max_lvl := int(cfg.get("max_level", 5))
		if int(passives[passive_id]) < max_lvl:
			passives[passive_id] = int(passives[passive_id]) + 1
	elif passives.size() < MAX_PASSIVES:
		passives[passive_id] = 1

	if player:
		player.set_passives(passives)
	GameState.inventory_changed.emit()


func apply_upgrade_choice(choice: Dictionary) -> void:
	var kind := str(choice.get("kind", ""))
	var cid := str(choice.get("id", ""))
	match kind:
		"evolution":
			evolve_weapon(cid)
		"weapon":
			add_or_level_weapon(cid)
		"passive":
			add_or_level_passive(cid)
		"heal":
			if player:
				player.heal(30.0)


func get_upgrade_choices(count: int = 3) -> Array[Dictionary]:
	var pool: Array[Dictionary] = []

	# 1. Check eligible evolutions first
	for w in weapons:
		if w.is_evolved:
			continue
		var evo_id := str(w.config.get("evolution_id", ""))
		var req_passive := str(w.config.get("evolution_passive", ""))
		if evo_id != "" and w.level >= w.get_max_level() and (req_passive == "" or passives.has(req_passive)):
			var evo_cfg: Dictionary = DataRegistry.evolutions.get(evo_id, {})
			if not evo_cfg.is_empty():
				pool.append({
					"kind": "evolution",
					"id": evo_id,
					"name": evo_cfg.get("name", evo_id),
					"description": evo_cfg.get("description", ""),
					"icon": evo_cfg.get("icon", ""),
					"level": 1,
					"max_level": 1,
					"rarity": "evolution"
				})

	# 2. Weapons (level up existing or add new)
	var owned_weapon_ids := {}
	for w in weapons:
		owned_weapon_ids[w.id] = true
		if w.can_level_up():
			pool.append({
				"kind": "weapon",
				"id": w.id,
				"name": w.config.get("name", w.id),
				"description": w.config.get("description", ""),
				"icon": w.config.get("icon", ""),
				"level": w.level + 1,
				"max_level": w.get_max_level(),
				"rarity": "uncommon"
			})

	if weapons.size() < MAX_WEAPONS:
		for wid in DataRegistry.weapons.keys():
			if owned_weapon_ids.has(wid):
				continue
			var wcfg: Dictionary = DataRegistry.weapons[wid]
			pool.append({
				"kind": "weapon",
				"id": wid,
				"name": wcfg.get("name", wid),
				"description": wcfg.get("description", ""),
				"icon": wcfg.get("icon", ""),
				"level": 1,
				"max_level": int(wcfg.get("max_level", 5)),
				"rarity": "rare"
			})

	# 3. Passives
	for pid in DataRegistry.passives.keys():
		var pcfg: Dictionary = DataRegistry.passives[pid]
		var cur_lvl := int(passives.get(pid, 0))
		var max_lvl := int(pcfg.get("max_level", 5))
		if cur_lvl > 0 and cur_lvl < max_lvl:
			pool.append({
				"kind": "passive",
				"id": pid,
				"name": pcfg.get("name", pid),
				"description": pcfg.get("description", ""),
				"icon": pcfg.get("icon", ""),
				"level": cur_lvl + 1,
				"max_level": max_lvl,
				"rarity": pcfg.get("rarity", "common")
			})
		elif cur_lvl == 0 and passives.size() < MAX_PASSIVES:
			pool.append({
				"kind": "passive",
				"id": pid,
				"name": pcfg.get("name", pid),
				"description": pcfg.get("description", ""),
				"icon": pcfg.get("icon", ""),
				"level": 1,
				"max_level": max_lvl,
				"rarity": pcfg.get("rarity", "common")
			})

	# Prioritize evolutions, then shuffle rest
	var evolutions: Array[Dictionary] = []
	var others: Array[Dictionary] = []
	for item in pool:
		if item["kind"] == "evolution":
			evolutions.append(item)
		else:
			others.append(item)
	others.shuffle()

	var chosen: Array[Dictionary] = []
	for ev in evolutions:
		if chosen.size() < count:
			chosen.append(ev)
	for ot in others:
		if chosen.size() < count:
			chosen.append(ot)

	if chosen.is_empty():
		chosen.append({
			"kind": "heal",
			"id": "vital_surge",
			"name": "Vital Surge",
			"description": "Restore 30 HP immediately.",
			"icon": "",
			"level": 1,
			"max_level": 1,
			"rarity": "common"
		})
	return chosen


func _physics_process(delta: float) -> void:
	if not GameState.is_run_active or player == null or sim_bridge == null or enemy_manager == null:
		return

	_step_weapons(delta)
	_step_projectiles(delta)
	_step_orbitals(delta)
	_step_aoe_zones(delta)
	_step_turrets(delta)
	_step_vfx(delta)
	_step_damage_labels(delta)


func _step_weapons(delta: float) -> void:
	for w in weapons:
		var cat := str(w.config.get("category", ""))
		if cat == "orbital":
			continue
		w.cooldown_timer -= delta
		if w.cooldown_timer <= 0.0:
			w.cooldown_timer = w.get_cooldown(player.cooldown_mult)
			_fire_weapon(w)


func _fire_weapon(w: WeaponInstance) -> void:
	match w.id:
		"void_cleave", "eclipse_rend":
			_fire_melee(w)
		"astral_bolt", "starfall_barrage", "crimson_lance":
			_fire_projectile_weapon(w)
		"chain_arc", "tempest_conduit":
			_fire_chain(w)
		"plague_flask", "blight_cataclysm":
			_fire_plague_flask(w)
		"void_revolver":
			_fire_void_revolver(w)
		"photon_shotgun":
			_fire_photon_shotgun(w)
		"frost_nova":
			_fire_frost_nova(w)
		"void_turret":
			_summon_turret(w)


func _fire_melee(w: WeaponInstance) -> void:
	var dmg := w.get_damage(player.might)
	var rad := w.get_range(player.area)
	var is_360 := (w.id == "eclipse_rend")
	var aim_dir := player.facing_dir.normalized()
	if aim_dir.length_squared() < 0.001:
		aim_dir = Vector2.RIGHT
	if not is_360:
		var nearest_id := sim_bridge.query_nearest_enemy(player.global_position.x, player.global_position.y, rad * 1.35)
		if nearest_id != -1 and enemy_manager.has_enemy(nearest_id):
			var to_enemy := enemy_manager.get_enemy_pos(nearest_id) - player.global_position
			if to_enemy.length_squared() > 0.001:
				aim_dir = to_enemy.normalized()
	var base_angle := aim_dir.angle()
	var count := 2 if is_360 else 1

	AudioManager.play_sfx("slash")
	var slash_tex := _slash_tex if _slash_tex != null else SimBridge.load_texture_or_fallback("res://assets/svg/effects/void_slash.svg", Vector2i(24, 24), Color(0.616, 0.306, 0.867))
	for c in range(count):
		var ang := base_angle + (float(c) * PI if is_360 else 0.0)
		var sp := Sprite2D.new()
		sp.texture = slash_tex
		sp.position = player.global_position + Vector2.from_angle(ang) * (rad * 0.45)
		sp.rotation = ang
		var sc := maxf(1.2, rad / 24.0)
		sp.scale = Vector2(sc * 0.8, sc * 0.8)
		sp.z_index = 6
		add_child(sp)
		var tw := create_tween()
		tw.tween_property(sp, "scale", Vector2(sc * 1.25, sc * 1.25), 0.18)
		tw.parallel().tween_property(sp, "modulate:a", 0.0, 0.20)
		tw.tween_callback(sp.queue_free)

	var ids := sim_bridge.query_enemies_in_radius(player.global_position.x, player.global_position.y, rad)
	var status := {"type": "bleed", "duration": 2.5 * player.duration_mult, "potency": dmg * 0.25} if is_360 else {}
	for eid in ids:
		var epos := enemy_manager.get_enemy_pos(int(eid))
		if not is_360:
			var to_e := epos - player.global_position
			if to_e.length_squared() > 0.001 and to_e.normalized().dot(aim_dir) < cos(deg_to_rad(75.0)):
				continue
		enemy_manager.damage_enemy(int(eid), dmg, player.crit_chance, player.global_position, 45.0, status)


func _fire_projectile_weapon(w: WeaponInstance) -> void:
	var ppos := player.global_position
	var rng := w.get_range(player.area)
	var count := w.get_projectile_count()
	var dmg := w.get_damage(player.might)
	var spd := w.get_speed() * (1.0 + float(passives.get("arcane_lens", 0)) * 0.12)
	var pierce := w.get_pierce()
	var homing := w.get_homing()

	var target_id := sim_bridge.query_nearest_enemy(ppos.x, ppos.y, rng)
	var base_dir := player.facing_dir.normalized()
	if base_dir.length_squared() < 0.001:
		base_dir = Vector2.RIGHT
	if target_id != -1 and enemy_manager.has_enemy(target_id):
		var to_t := enemy_manager.get_enemy_pos(target_id) - ppos
		if to_t.length_squared() > 0.001:
			base_dir = to_t.normalized()

	AudioManager.play_sfx("bolt")
	var spread := 0.18
	for i in range(count):
		var offset_ang := (float(i) - float(count - 1) * 0.5) * spread
		var dir := base_dir.rotated(offset_ang)
		_spawn_player_projectile(w.id, ppos, dir * spd, dmg, pierce, rng / maxf(40.0, spd), homing, false)


func _fire_void_revolver(w: WeaponInstance) -> void:
	var ppos := player.global_position
	var rng := w.get_range(player.area)
	var count := w.get_projectile_count()
	var dmg := w.get_damage(player.might)
	var spd := maxf(320.0, w.get_speed() * 1.45) * (1.0 + float(passives.get("arcane_lens", 0)) * 0.12)
	var pierce := maxi(2, w.get_pierce())
	var homing := w.get_homing()

	var target_id := sim_bridge.query_nearest_enemy(ppos.x, ppos.y, rng)
	var base_dir := player.facing_dir.normalized()
	if base_dir.length_squared() < 0.001:
		base_dir = Vector2.RIGHT
	if target_id != -1 and enemy_manager.has_enemy(target_id):
		var to_t := enemy_manager.get_enemy_pos(target_id) - ppos
		if to_t.length_squared() > 0.001:
			base_dir = to_t.normalized()

	AudioManager.play_sfx("slash")
	var spread := 0.05
	for i in range(count):
		var offset_ang := (float(i) - float(count - 1) * 0.5) * spread
		var dir := base_dir.rotated(offset_ang)
		_spawn_player_projectile(w.id, ppos + dir * 6.0, dir * spd, dmg, pierce, rng / maxf(40.0, spd), homing, false)


func _fire_photon_shotgun(w: WeaponInstance) -> void:
	var ppos := player.global_position
	var rng := w.get_range(player.area)
	var pellets := maxi(5, w.get_projectile_count() + 3)
	var dmg := w.get_damage(player.might) * 0.65
	var spd := maxf(240.0, w.get_speed()) * (1.0 + float(passives.get("arcane_lens", 0)) * 0.12)
	var pierce := w.get_pierce()

	var target_id := sim_bridge.query_nearest_enemy(ppos.x, ppos.y, rng)
	var base_dir := player.facing_dir.normalized()
	if base_dir.length_squared() < 0.001:
		base_dir = Vector2.RIGHT
	if target_id != -1 and enemy_manager.has_enemy(target_id):
		var to_t := enemy_manager.get_enemy_pos(target_id) - ppos
		if to_t.length_squared() > 0.001:
			base_dir = to_t.normalized()

	AudioManager.play_sfx("explosion")
	if player.has_method("trigger_screen_shake"):
		player.trigger_screen_shake(0.22, 0.04)
	var cone := 0.52
	var step := cone / float(maxi(1, pellets - 1))
	for i in range(pellets):
		var offset_ang := -cone * 0.5 + float(i) * step + randf_range(-0.04, 0.04)
		var dir := base_dir.rotated(offset_ang)
		var pellet_spd := spd * randf_range(0.90, 1.10)
		_spawn_player_projectile(w.id, ppos + dir * 4.0, dir * pellet_spd, dmg, pierce, (rng * 0.78) / maxf(40.0, pellet_spd), 0.0, true)


func _spawn_player_projectile(weapon_id: String, pos: Vector2, vel: Vector2, dmg: float, pierce: int, lifetime: float, homing: float, is_split: bool) -> void:
	var pid := _next_proj_id
	_next_proj_id += 1
	sim_bridge.spawn_projectile(pid, pos.x, pos.y, vel.x, vel.y, 5.0, dmg, pierce, lifetime, homing)

	var sp := Sprite2D.new()
	sp.texture = _proj_textures.get(weapon_id, _proj_textures["astral_bolt"])
	sp.position = pos
	sp.rotation = vel.angle()
	if is_split:
		sp.scale = Vector2(0.75, 0.75)
	add_child(sp)

	_proj_meta[pid] = {
		"weapon_id": weapon_id,
		"damage": dmg,
		"is_split": is_split,
		"sprite": sp
	}


func _step_projectiles(delta: float) -> void:
	var res := sim_bridge.step_projectiles(delta)
	var positions: PackedFloat32Array = res.get("positions", PackedFloat32Array())
	var hits: PackedInt32Array = res.get("hits", PackedInt32Array())
	var expired: PackedInt32Array = res.get("expired", PackedInt32Array())

	var pos_count := positions.size() / 3
	for i in range(pos_count):
		var pid := int(positions[i * 3])
		if _proj_meta.has(pid):
			var sp: Sprite2D = _proj_meta[pid]["sprite"]
			if not is_instance_valid(sp):
				continue
			var new_pos := Vector2(positions[i * 3 + 1], positions[i * 3 + 2])
			var diff := new_pos - sp.position
			if diff.length_squared() > 0.01:
				sp.rotation = diff.angle()
			sp.position = new_pos

	var hit_count := hits.size() / 2
	for i in range(hit_count):
		var pid := int(hits[i * 2])
		var eid := int(hits[i * 2 + 1])
		if not _proj_meta.has(pid):
			continue
		var meta: Dictionary = _proj_meta[pid]
		var sp: Sprite2D = meta["sprite"]
		if not is_instance_valid(sp):
			continue
		enemy_manager.damage_enemy(eid, float(meta["damage"]), player.crit_chance, sp.position, 20.0)

		# Starfall Barrage splits into 2 mini-bolts on impact
		if str(meta["weapon_id"]) == "starfall_barrage" and not bool(meta["is_split"]):
			meta["is_split"] = true
			for s_idx in range(2):
				var ang := randf() * TAU
				var vel := Vector2(cos(ang), sin(ang)) * 220.0
				_spawn_player_projectile("starfall_barrage", sp.position, vel, float(meta["damage"]) * 0.45, 1, 0.45, 4.0, true)

	for pid in expired:
		if _proj_meta.has(int(pid)):
			var sp: Sprite2D = _proj_meta[int(pid)]["sprite"]
			if is_instance_valid(sp):
				sp.queue_free()
			_proj_meta.erase(int(pid))


func _fire_chain(w: WeaponInstance) -> void:
	var ppos := player.global_position
	var rng := w.get_range(player.area)
	var dmg := w.get_damage(player.might)
	var forks := w.get_projectile_count()
	var chains := w.get_pierce()
	var is_evolved := (w.id == "tempest_conduit")

	var first_id := sim_bridge.query_nearest_enemy(ppos.x, ppos.y, rng)
	if first_id == -1:
		return

	AudioManager.play_sfx("bolt")
	for _f in range(forks):
		var visited := {}
		var cur_pos := ppos
		var cur_id := first_id
		var pts: Array[Vector2] = [ppos]
		var status := {"type": "stun", "duration": 0.9, "potency": 1.0} if is_evolved else {}

		for _c in range(chains):
			if cur_id == -1 or visited.has(cur_id) or not enemy_manager.has_enemy(cur_id):
				break
			visited[cur_id] = true
			var epos := enemy_manager.get_enemy_pos(cur_id)
			pts.append(epos)
			enemy_manager.damage_enemy(cur_id, dmg, player.crit_chance, cur_pos, 10.0, status)
			cur_pos = epos

			# Find next unvisited enemy near cur_pos
			var candidates := sim_bridge.query_enemies_in_radius(cur_pos.x, cur_pos.y, 95.0)
			cur_id = -1
			for cid in candidates:
				if not visited.has(int(cid)):
					cur_id = int(cid)
					break

		if pts.size() >= 2:
			_chain_lines.append({
				"points": pts,
				"color": Color(0.792, 0.941, 0.973) if is_evolved else Color(0.298, 0.788, 0.941),
				"life": 0.16,
				"max_life": 0.16
			})


func _fire_plague_flask(w: WeaponInstance) -> void:
	var ppos := player.global_position
	var rng := w.get_range(player.area)
	var count := w.get_projectile_count()
	var dmg := w.get_damage(player.might)
	var is_evolved := (w.id == "blight_cataclysm")

	for _i in range(count):
		var target := ppos + Vector2(randf_range(-rng * 0.7, rng * 0.7), randf_range(-rng * 0.7, rng * 0.7))
		var tid := sim_bridge.query_nearest_enemy(ppos.x, ppos.y, rng)
		if tid != -1 and enemy_manager.has_enemy(tid) and _i == 0:
			target = enemy_manager.get_enemy_pos(tid)
		_aoe_zones.append({
			"pos": target,
			"radius": (42.0 if is_evolved else 28.0) * player.area,
			"dps_tick": dmg,
			"tick_timer": 0.0,
			"life": (4.0 if is_evolved else 3.0) * player.duration_mult,
			"evolved": is_evolved
		})


func _fire_frost_nova(w: WeaponInstance) -> void:
	var ppos := player.global_position
	var rad := w.get_range(player.area)
	var dmg := w.get_damage(player.might)
	AudioManager.play_sfx("explosion")
	_frost_rings.append({
		"pos": ppos,
		"radius": 8.0,
		"max_radius": rad,
		"life": 0.35,
		"max_life": 0.35
	})
	var ids := sim_bridge.query_enemies_in_radius(ppos.x, ppos.y, rad)
	var status := {"type": "slow", "duration": 2.2 * player.duration_mult, "potency": 0.50}
	for eid in ids:
		enemy_manager.damage_enemy(int(eid), dmg, player.crit_chance, ppos, 25.0, status)


func _summon_turret(w: WeaponInstance) -> void:
	if _turrets.size() >= 3:
		var oldest: Dictionary = _turrets.pop_front()
		var oldest_sp: Sprite2D = oldest["sprite"]
		if is_instance_valid(oldest_sp):
			oldest_sp.queue_free()
	var sp := Sprite2D.new()
	sp.texture = _proj_textures.get("void_turret")
	sp.position = player.global_position
	add_child(sp)
	_turrets.append({
		"pos": player.global_position,
		"fire_timer": 0.1,
		"life": 8.0 * player.duration_mult,
		"damage": w.get_damage(player.might),
		"range": w.get_range(player.area),
		"sprite": sp
	})


func _step_orbitals(delta: float) -> void:
	for w in weapons:
		if str(w.config.get("category", "")) != "orbital":
			continue
		var count := w.get_projectile_count()
		if not _orbitals.has(w.id):
			_orbitals[w.id] = {"angle": 0.0, "sprites": [], "hit_cd": {}}
		var orb: Dictionary = _orbitals[w.id]
		var sprites: Array = orb["sprites"]
		while sprites.size() < count:
			var sp := Sprite2D.new()
			sp.texture = _proj_textures.get(w.id, _proj_textures["orbiting_sigils"])
			add_child(sp)
			sprites.append(sp)

		if sprites.is_empty():
			continue
		orb["angle"] = float(orb["angle"]) + w.get_speed() * delta
		var rad := w.get_range(player.area)
		var dmg := w.get_damage(player.might)
		var hit_cd: Dictionary = orb["hit_cd"]
		for k in hit_cd.keys():
			hit_cd[k] = float(hit_cd[k]) - delta
			if float(hit_cd[k]) <= 0.0:
				hit_cd.erase(k)

		for i in range(sprites.size()):
			var ang := float(orb["angle"]) + float(i) * (TAU / float(sprites.size()))
			var pos := player.global_position + Vector2(cos(ang), sin(ang)) * rad
			var sp: Sprite2D = sprites[i]
			sp.position = pos
			sp.rotation = ang + PI * 0.5
			var ids := sim_bridge.query_enemies_in_radius(pos.x, pos.y, 14.0)
			for eid in ids:
				var id_int := int(eid)
				if hit_cd.has(id_int):
					continue
				hit_cd[id_int] = w.get_cooldown(player.cooldown_mult)
				enemy_manager.damage_enemy(id_int, dmg, player.crit_chance, player.global_position, 25.0)


func _clear_orbital(weapon_id: String) -> void:
	if not _orbitals.has(weapon_id):
		return
	for sp in _orbitals[weapon_id]["sprites"]:
		if is_instance_valid(sp):
			(sp as Sprite2D).queue_free()
	_orbitals.erase(weapon_id)


func _step_aoe_zones(delta: float) -> void:
	var i := _aoe_zones.size() - 1
	while i >= 0:
		var z: Dictionary = _aoe_zones[i]
		z["life"] = float(z["life"]) - delta
		z["tick_timer"] = float(z["tick_timer"]) - delta
		if float(z["tick_timer"]) <= 0.0:
			z["tick_timer"] = 0.45
			var pos: Vector2 = z["pos"]
			var rad: float = z["radius"]
			var ids := sim_bridge.query_enemies_in_radius(pos.x, pos.y, rad)
			var status := {"type": "armor_melt", "duration": 2.0, "potency": 2.0} if bool(z["evolved"]) else {}
			for eid in ids:
				enemy_manager.damage_enemy(int(eid), float(z["dps_tick"]), player.crit_chance, pos, 0.0, status)
		if float(z["life"]) <= 0.0:
			if bool(z["evolved"]):
				var pos: Vector2 = z["pos"]
				enemy_manager.damage_enemies_in_radius(pos, float(z["radius"]) * 1.25, float(z["dps_tick"]) * 2.2, player.crit_chance, 40.0)
			_aoe_zones.remove_at(i)
		i -= 1


func _step_turrets(delta: float) -> void:
	var i := _turrets.size() - 1
	while i >= 0:
		var t: Dictionary = _turrets[i]
		t["life"] = float(t["life"]) - delta
		if float(t["life"]) <= 0.0:
			var tsp: Sprite2D = t["sprite"]
			if is_instance_valid(tsp):
				tsp.queue_free()
			_turrets.remove_at(i)
			i -= 1
			continue
		t["fire_timer"] = float(t["fire_timer"]) - delta
		if float(t["fire_timer"]) <= 0.0:
			t["fire_timer"] = 0.55 * player.cooldown_mult
			var pos: Vector2 = t["pos"]
			var tid := sim_bridge.query_nearest_enemy(pos.x, pos.y, float(t["range"]))
			if tid != -1 and enemy_manager.has_enemy(tid):
				var dir := (enemy_manager.get_enemy_pos(tid) - pos).normalized()
				_spawn_player_projectile("astral_bolt", pos, dir * 195.0, float(t["damage"]), 1, 1.1, 2.0, true)
		i -= 1


func _step_vfx(delta: float) -> void:
	for arr in [_melee_arcs, _chain_lines, _frost_rings]:
		var idx: int = arr.size() - 1
		while idx >= 0:
			arr[idx]["life"] = float(arr[idx]["life"]) - delta
			if float(arr[idx]["life"]) <= 0.0:
				arr.remove_at(idx)
			idx -= 1
	for fr in _frost_rings:
		var t := 1.0 - clampf(float(fr["life"]) / float(fr["max_life"]), 0.0, 1.0)
		fr["radius"] = lerpf(8.0, float(fr["max_radius"]), t)
	queue_redraw()


var _plague_pool_tex: Texture2D = null


func _draw() -> void:
	if _plague_pool_tex == null and ResourceLoader.exists("res://assets/svg/effects/plague_pool.svg"):
		_plague_pool_tex = load("res://assets/svg/effects/plague_pool.svg")
	for z in _aoe_zones:
		var center := to_local(z["pos"] as Vector2)
		var r := float(z["radius"])
		if _plague_pool_tex != null:
			var tint := Color(1.0, 1.0, 1.0, 0.72) if bool(z["evolved"]) else Color(1.0, 1.0, 1.0, 0.58)
			draw_texture_rect(_plague_pool_tex, Rect2(center - Vector2(r, r), Vector2(r * 2.0, r * 2.0)), false, tint)
		else:
			var col := Color(0.718, 0.969, 0.612, 0.25) if bool(z["evolved"]) else Color(0.392, 0.875, 0.420, 0.22)
			draw_circle(center, r, col)

	for m in _melee_arcs:
		var alpha := clampf(float(m["life"]) / float(m["max_life"]), 0.0, 1.0)
		var col: Color = m["color"]
		col.a = alpha
		var span: float = m["arc_span"]
		var ang: float = m["angle"]
		draw_arc(to_local(m["pos"] as Vector2), float(m["radius"]), ang - span * 0.5, ang + span * 0.5, 20, col, 4.0)

	for c in _chain_lines:
		var alpha := clampf(float(c["life"]) / float(c["max_life"]), 0.0, 1.0)
		var col: Color = c["color"]
		col.a = alpha
		var pts: Array = c["points"]
		for idx in range(pts.size() - 1):
			draw_line(to_local(pts[idx] as Vector2), to_local(pts[idx + 1] as Vector2), col, 2.0)

	for fr in _frost_rings:
		var alpha := clampf(float(fr["life"]) / float(fr["max_life"]), 0.0, 1.0)
		draw_arc(to_local(fr["pos"] as Vector2), float(fr["radius"]), 0.0, TAU, 28, Color(0.792, 0.941, 0.973, alpha), 2.5)


func spawn_damage_number(pos: Vector2, amount: float, is_crit: bool) -> void:
	var settings: Dictionary = SaveManager.data.get("settings", {})
	if not bool(settings.get("damage_numbers", true)):
		return
	var target_item: Dictionary = {}
	var oldest_life := INF
	for item in _dmg_labels:
		if not bool(item["active"]):
			target_item = item
			break
		if float(item["life"]) < oldest_life:
			oldest_life = float(item["life"])
			target_item = item
	if target_item.is_empty():
		return
	target_item["active"] = true
	target_item["life"] = 0.48
	target_item["vel"] = Vector2(randf_range(-10.0, 10.0), -26.0)
	var lbl: Label = target_item["label"]
	var display_amt := maxi(1, int(round(amount))) if amount > 0.0 else 0
	lbl.text = "%d%s" % [display_amt, "!" if is_crit else ""]
	lbl.modulate = Color(0.957, 0.769, 0.188) if is_crit else Color(0.945, 0.925, 0.973)
	lbl.position = pos + Vector2(-8, -14)
	lbl.scale = Vector2(1.45, 1.45) if is_crit else Vector2.ONE
	lbl.visible = true
	if is_crit:
		var ctw := lbl.create_tween()
		ctw.tween_property(lbl, "scale", Vector2(1.05, 1.05), 0.16).set_ease(Tween.EASE_OUT)


func _step_damage_labels(delta: float) -> void:
	for item in _dmg_labels:
		if not bool(item["active"]):
			continue
		item["life"] = float(item["life"]) - delta
		var lbl: Label = item["label"]
		if float(item["life"]) <= 0.0:
			item["active"] = false
			lbl.visible = false
		else:
			lbl.position += (item["vel"] as Vector2) * delta
			lbl.modulate.a = clampf(float(item["life"]) / 0.48, 0.0, 1.0)


func get_summary_data() -> Dictionary:
	var w_list: Array[Dictionary] = []
	for w in weapons:
		w_list.append({"id": w.id, "name": w.config.get("name", w.id), "level": w.level, "evolved": w.is_evolved})
	var p_list: Array[Dictionary] = []
	for pid in passives.keys():
		p_list.append({"id": pid, "level": passives[pid]})
	return {"weapons": w_list, "passives": p_list}
