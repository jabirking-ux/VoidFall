class_name PlayerController
extends CharacterBody2D
## Player character controller with 8-directional movement, animated SVG sprite swapping,
## active abilities (phase_dash, nova_pulse, aegis_slam), and stat aggregation.

signal ability_triggered(ability_id: String, origin: Vector2, radius: float, damage: float)
signal player_died()

const ARENA_SIZE := 1600.0
const ANIM_INTERVAL := 0.16

@onready var sprite: Sprite2D = $Sprite2D
@onready var collision_shape: CollisionShape2D = $CollisionShape2D
@onready var pickup_area: Area2D = $PickupArea
@onready var pickup_shape: CollisionShape2D = $PickupArea/CollisionShape2D
@onready var camera: Camera2D = $Camera2D

var character_id: String = "vael"
var character_cfg: Dictionary = {}
var ability_id: String = "phase_dash"
var ability_cd_total: float = 3.5
var ability_cd_remaining: float = 0.0
var _regen_timer: float = 0.0
var _base_kill_heal_counter: int = 0

# Aggregated effective stats
var max_hp: float = 100.0
var current_hp: float = 100.0
var move_speed: float = 98.0
var armor: float = 1.0
var might: float = 1.0
var area: float = 1.0
var cooldown_mult: float = 1.0
var duration_mult: float = 1.0
var pickup_radius: float = 38.0
var crit_chance: float = 0.10
var vampiric_level: int = 0

var facing_dir: Vector2 = Vector2.RIGHT
var _passives: Dictionary = {}
var _kill_heal_counter: int = 0

# Animation & feedback
var _textures: Dictionary = {} # idle_0, idle_1, walk_0, walk_1
var _anim_timer: float = 0.0
var _anim_frame: int = 0
var _invuln_timer: float = 0.0
var _hit_flash_timer: float = 0.0
var _shake_timer: float = 0.0
var _shake_intensity: float = 0.0

# Active ability state
var _dash_timer: float = 0.0
var _dash_dir: Vector2 = Vector2.RIGHT
var _dash_wake_timer: float = 0.0
var _ward_timer: float = 0.0
var _vfx_rings: Array[Dictionary] = [] # {pos, radius, max_radius, color, life, max_life}

# External references set by ArenaManager
var enemy_manager: Node = null
var weapon_manager: Node = null


func _ready() -> void:
	add_to_group("player")
	initialize_character(GameState.selected_character_id)


func initialize_character(char_id: String) -> void:
	character_id = char_id
	character_cfg = DataRegistry.characters.get(char_id, {})
	if character_cfg.is_empty() and not DataRegistry.characters.is_empty():
		character_id = DataRegistry.characters.keys()[0]
		character_cfg = DataRegistry.characters[character_id]

	var ab: Dictionary = character_cfg.get("active_ability", {})
	ability_id = str(ab.get("id", "phase_dash"))
	ability_cd_total = float(ab.get("cooldown", 3.5))
	ability_cd_remaining = 0.0

	_load_character_sprites(str(character_cfg.get("sprite_base", "res://assets/svg/characters/vael")))
	recalculate_stats(true)
	GameState.ability_cooldown_changed.emit(0.0, ability_cd_total)


func _load_character_sprites(sprite_base: String) -> void:
	var fallback_col := Color(0.616, 0.306, 0.867)
	if character_id == "lyra":
		fallback_col = Color(0.298, 0.788, 0.941)
	elif character_id == "kael":
		fallback_col = Color(0.957, 0.769, 0.188)

	for state_name in ["idle_0", "idle_1", "walk_0", "walk_1", "walk_2", "walk_3", "walk_4", "walk_5", "walk_6", "walk_7"]:
		var path := "%s_%s.svg" % [sprite_base, state_name]
		_textures[state_name] = SimBridge.load_texture_or_fallback(path, Vector2i(24, 24), fallback_col)

	if sprite and _textures.has("idle_0"):
		sprite.texture = _textures["idle_0"]


func set_passives(passives: Dictionary) -> void:
	_passives = passives.duplicate()
	recalculate_stats(false)


func recalculate_stats(reset_hp: bool = false) -> void:
	var base: Dictionary = character_cfg.get("stats", {})
	var old_max := max_hp

	var base_hp := float(base.get("max_hp", 100.0)) + SaveManager.get_meta_bonus("max_hp")
	var iron_lvl := int(_passives.get("iron_core", 0))
	base_hp += float(iron_lvl) * 12.0
	max_hp = maxf(10.0, base_hp)
	if GameState.is_hacker_fight:
		max_hp = 700.0
	elif GameState.is_majin_stage():
		max_hp = maxf(max_hp, 600.0)

	if reset_hp:
		current_hp = max_hp
	elif max_hp > old_max:
		current_hp = minf(max_hp, current_hp + (max_hp - old_max))
	else:
		current_hp = minf(max_hp, current_hp)

	var speed_mult := 1.0 + SaveManager.get_meta_bonus("move_speed_mult") + float(_passives.get("swift_boots", 0)) * 0.10
	move_speed = float(base.get("move_speed", 90.0)) * 1.15 * speed_mult + 3.0

	armor = float(base.get("armor", 0.0)) + SaveManager.get_meta_bonus("armor") + float(iron_lvl) * 1.5
	might = (float(base.get("might", 1.0)) + SaveManager.get_meta_bonus("might") + float(_passives.get("might_tome", 0)) * 0.12) * 1.05
	area = float(base.get("area", 1.0)) + float(_passives.get("arcane_lens", 0)) * 0.12 + float(_passives.get("alchemist_vial", 0)) * 0.15
	cooldown_mult = maxf(0.35, float(base.get("cooldown_mult", 1.0)) - float(_passives.get("storm_coil", 0)) * 0.08)
	duration_mult = 1.0 + float(_passives.get("alchemist_vial", 0)) * 0.15
	pickup_radius = float(base.get("pickup_radius", 36.0)) * (1.0 + float(_passives.get("magnet_core", 0)) * 0.25)
	vampiric_level = int(_passives.get("vampiric_fang", 0))
	crit_chance = clampf(float(base.get("crit_chance", 0.05)) + float(vampiric_level) * 0.03, 0.0, 0.85)

	if pickup_shape and pickup_shape.shape is CircleShape2D:
		(pickup_shape.shape as CircleShape2D).radius = pickup_radius

	GameState.hp_changed.emit(current_hp, max_hp)


func _physics_process(delta: float) -> void:
	if not GameState.is_run_active:
		return

	_update_timers(delta)
	_handle_movement(delta)
	_handle_ability_input()
	_update_animation(delta)
	_update_vfx(delta)


func _update_timers(delta: float) -> void:
	_regen_timer += delta
	var regen_interval := 0.5 if GameState.is_majin_stage() else (1.0 if GameState.is_hacker_fight else 5.0)
	if _regen_timer >= regen_interval:
		_regen_timer -= regen_interval
		if current_hp > 0.0 and current_hp < max_hp:
			heal(2.0 if GameState.is_hacker_fight else 0.5)
	if _invuln_timer > 0.0:
		_invuln_timer = maxf(0.0, _invuln_timer - delta)
	if _ward_timer > 0.0:
		_ward_timer = maxf(0.0, _ward_timer - delta)
	if _hit_flash_timer > 0.0:
		_hit_flash_timer = maxf(0.0, _hit_flash_timer - delta)
		if sprite:
			sprite.modulate = Color(1.0, 0.35, 0.35, 1.0) if _hit_flash_timer > 0.0 else Color.WHITE
	elif sprite and _ward_timer > 0.0:
		sprite.modulate = Color(0.95, 0.85, 0.45, 1.0)
	elif sprite and _dash_timer > 0.0:
		sprite.modulate = Color(0.75, 0.45, 1.0, 0.75)
	elif sprite:
		sprite.modulate = Color.WHITE

	if ability_cd_remaining > 0.0:
		ability_cd_remaining = maxf(0.0, ability_cd_remaining - delta)
		GameState.ability_cooldown_changed.emit(ability_cd_remaining, ability_cd_total)

	if _shake_timer > 0.0 and camera:
		_shake_timer = maxf(0.0, _shake_timer - delta)
		if _shake_timer > 0.0:
			camera.offset = Vector2(randf_range(-_shake_intensity, _shake_intensity), randf_range(-_shake_intensity, _shake_intensity))
		else:
			camera.offset = Vector2.ZERO


func _handle_movement(delta: float) -> void:
	var input_vec := Input.get_vector("move_left", "move_right", "move_up", "move_down")
	if GameState.controls_reversed:
		input_vec = -input_vec
	if input_vec.length_squared() > 0.01:
		facing_dir = input_vec.normalized()
		if sprite and absf(input_vec.x) > 0.05:
			sprite.flip_h = input_vec.x < 0.0

	if _dash_timer > 0.0:
		_dash_timer = maxf(0.0, _dash_timer - delta)
		velocity = _dash_dir * move_speed * 3.95
		_dash_wake_timer -= delta
		if _dash_wake_timer <= 0.0:
			_dash_wake_timer = 0.06
			_spawn_ring(global_position, 22.0 * area, Color(0.616, 0.306, 0.867, 0.75), 0.28)
			if enemy_manager and enemy_manager.has_method("damage_enemies_in_radius"):
				enemy_manager.damage_enemies_in_radius(global_position, 24.0 * area, 18.0 * might, crit_chance)
	else:
		velocity = input_vec.normalized() * move_speed

	move_and_slide()
	global_position.x = clampf(global_position.x, 16.0, ARENA_SIZE - 16.0)
	global_position.y = clampf(global_position.y, 16.0, ARENA_SIZE - 16.0)


func _handle_ability_input() -> void:
	if Input.is_action_just_pressed("active_ability") and ability_cd_remaining <= 0.0:
		_activate_ability()


func _activate_ability() -> void:
	if ability_id == "aegis_slam":
		var steps := floorf(GameState.run_elapsed / 30.0)
		ability_cd_remaining = maxf(3.5, ability_cd_total * pow(0.94, steps) * cooldown_mult)
	elif ability_id == "phase_dash":
		ability_cd_remaining = ability_cd_total * 0.78 * cooldown_mult
	else:
		ability_cd_remaining = ability_cd_total * cooldown_mult
	GameState.ability_cooldown_changed.emit(ability_cd_remaining, ability_cd_total * cooldown_mult)
	_punch_sprite_scale(Vector2(1.16, 1.16), 0.15)

	match ability_id:
		"phase_dash":
			_dash_dir = facing_dir if facing_dir.length_squared() > 0.01 else Vector2.RIGHT
			_dash_timer = 0.27
			_invuln_timer = maxf(_invuln_timer, 0.32)
			_dash_wake_timer = 0.0
			AudioManager.play_sfx("dash")
			ability_triggered.emit("phase_dash", global_position, 24.0 * area, 18.0 * might)
		"nova_pulse":
			var rad := 115.0 * area
			var dmg := 44.0 * might
			_spawn_ring(global_position, rad, Color(0.298, 0.788, 0.941, 0.85), 0.35)
			var pulse_sp := Sprite2D.new()
			pulse_sp.texture = SimBridge.load_texture_or_fallback("res://assets/svg/effects/frost_ring.svg", Vector2i(32, 32), Color(0.298, 0.788, 0.941))
			pulse_sp.position = global_position
			pulse_sp.scale = Vector2(0.5, 0.5)
			pulse_sp.z_index = 6
			get_parent().add_child(pulse_sp)
			var ptw := create_tween()
			var target_sc := maxf(1.5, rad / 16.0)
			ptw.tween_property(pulse_sp, "scale", Vector2(target_sc, target_sc), 0.28)
			ptw.parallel().tween_property(pulse_sp, "modulate:a", 0.0, 0.30)
			ptw.tween_callback(pulse_sp.queue_free)
			AudioManager.play_sfx("explosion")
			trigger_screen_shake(2.5)
			if enemy_manager and enemy_manager.has_method("damage_enemies_in_radius"):
				enemy_manager.damage_enemies_in_radius(global_position, rad, dmg, crit_chance, 95.0)
			ability_triggered.emit("nova_pulse", global_position, rad, dmg)
		"aegis_slam":
			var rad := 75.0 * area
			var dmg := 40.0 * might
			_ward_timer = 2.0 * duration_mult
			_invuln_timer = maxf(_invuln_timer, 0.6)
			_spawn_ring(global_position, rad, Color(0.957, 0.769, 0.188, 0.85), 0.40)
			var slam_sp := Sprite2D.new()
			slam_sp.texture = SimBridge.load_texture_or_fallback("res://assets/svg/effects/frost_ring.svg", Vector2i(32, 32), Color(0.957, 0.769, 0.188))
			slam_sp.position = global_position
			slam_sp.modulate = Color(0.957, 0.769, 0.188, 0.95)
			slam_sp.scale = Vector2(0.5, 0.5)
			slam_sp.z_index = 6
			get_parent().add_child(slam_sp)
			var stw := create_tween()
			var slam_sc := maxf(1.4, rad / 16.0)
			stw.tween_property(slam_sp, "scale", Vector2(slam_sc, slam_sc), 0.30)
			stw.parallel().tween_property(slam_sp, "modulate:a", 0.0, 0.32)
			stw.tween_callback(slam_sp.queue_free)
			AudioManager.play_sfx("explosion")
			trigger_screen_shake(3.5)
			if enemy_manager and enemy_manager.has_method("damage_enemies_in_radius"):
				enemy_manager.damage_enemies_in_radius(global_position, rad, dmg, crit_chance, 40.0, 1.5)
			ability_triggered.emit("aegis_slam", global_position, rad, dmg)


func _update_animation(delta: float) -> void:
	_anim_timer += delta
	if _anim_timer < ANIM_INTERVAL:
		return
	_anim_timer -= ANIM_INTERVAL
	_anim_frame = (_anim_frame + 1) % 2
	var is_moving := velocity.length_squared() > 4.0
	var key := ("walk_%d" if is_moving else "idle_%d") % _anim_frame
	if sprite and _textures.has(key):
		sprite.texture = _textures[key]


func _spawn_ring(pos: Vector2, max_rad: float, col: Color, duration: float) -> void:
	_vfx_rings.append({
		"pos": pos,
		"radius": 6.0,
		"max_radius": max_rad,
		"color": col,
		"life": duration,
		"max_life": duration
	})


func _update_vfx(delta: float) -> void:
	if _vfx_rings.is_empty():
		return
	var i := _vfx_rings.size() - 1
	while i >= 0:
		var r: Dictionary = _vfx_rings[i]
		r["life"] = float(r["life"]) - delta
		if float(r["life"]) <= 0.0:
			_vfx_rings.remove_at(i)
		else:
			var t := 1.0 - (float(r["life"]) / float(r["max_life"]))
			r["radius"] = lerpf(8.0, float(r["max_radius"]), t)
		i -= 1
	queue_redraw()


func _draw() -> void:
	for r in _vfx_rings:
		var alpha := clampf(float(r["life"]) / float(r["max_life"]), 0.0, 1.0)
		var col: Color = r["color"]
		col.a *= alpha
		var local_pos := to_local(r["pos"] as Vector2)
		draw_arc(local_pos, float(r["radius"]), 0.0, TAU, 32, col, 2.5)


func take_damage(raw_amount: float) -> void:
	if not GameState.is_run_active or _invuln_timer > 0.0:
		return
	var dmg := maxf(1.0, raw_amount - armor)
	if _ward_timer > 0.0:
		dmg *= 0.35
	current_hp = maxf(0.0, current_hp - dmg)
	_invuln_timer = 0.45
	_hit_flash_timer = 0.16
	_punch_sprite_scale(Vector2(1.18, 0.84), 0.14)
	AudioManager.play_sfx("player_hurt")
	trigger_screen_shake(3.0)
	GameState.hp_changed.emit(current_hp, max_hp)

	if current_hp <= 0.0:
		player_died.emit()
		var extra := {}
		if weapon_manager and weapon_manager.has_method("get_summary_data"):
			extra = weapon_manager.get_summary_data()
		GameState.finish_run(false, extra)


var _scale_tween: Tween


func _punch_sprite_scale(target_scale: Vector2, duration: float) -> void:
	if not sprite:
		return
	if _scale_tween and _scale_tween.is_valid():
		_scale_tween.kill()
	sprite.scale = target_scale
	_scale_tween = create_tween().set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_BACK)
	_scale_tween.tween_property(sprite, "scale", Vector2.ONE, duration)


func heal(amount: float) -> void:
	if not GameState.is_run_active or current_hp <= 0.0:
		return
	current_hp = minf(max_hp, current_hp + amount)
	GameState.hp_changed.emit(current_hp, max_hp)


func on_enemy_killed() -> void:
	_base_kill_heal_counter += 1
	if GameState.selected_stage_id == "the_kingdom":
		var k_req := 2 if GameState.run_elapsed >= 300.0 else 3
		if _base_kill_heal_counter >= k_req or (_base_kill_heal_counter >= 1 and randf() < 0.25):
			_base_kill_heal_counter = 0
			heal(0.5)
	else:
		var req_kills := 4 if GameState.run_elapsed >= 300.0 else 6
		if _base_kill_heal_counter >= req_kills:
			_base_kill_heal_counter = 0
			heal(0.75)
	if vampiric_level <= 0:
		return
	_kill_heal_counter += 1
	var threshold := maxi(6, 16 - vampiric_level * 2)
	if _kill_heal_counter >= threshold:
		_kill_heal_counter = 0
		heal(1.0)


func trigger_screen_shake(intensity: float, duration: float = 0.18) -> void:
	var settings: Dictionary = SaveManager.data.get("settings", {})
	if not bool(settings.get("screen_shake", true)):
		return
	_shake_intensity = maxf(_shake_intensity, intensity)
	_shake_timer = maxf(_shake_timer, duration)
