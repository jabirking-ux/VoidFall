class_name EnemyUnit
extends Node2D
## Pooled enemy instance synced with SimBridge spatial steering.

@onready var sprite: Sprite2D = $Sprite2D

var sim_id: int = -1
var active: bool = false
var archetype_id: String = "void_mite"
var archetype: String = "swarm"
var ai_type: int = 0

var max_hp: float = 18.0
var hp: float = 18.0
var base_speed: float = 52.0
var current_speed: float = 52.0
var damage: float = 7.0
var armor: float = 0.0
var radius: float = 6.0
var xp_value: int = 1
var is_shielded: bool = false
var facing_x: float = 1.0

# Status effects
var slow_timer: float = 0.0
var slow_factor: float = 1.0
var stun_timer: float = 0.0
var bleed_timer: float = 0.0
var bleed_dps: float = 0.0
var armor_melt: float = 0.0
var hit_flash_timer: float = 0.0
var action_timer: float = 2.0

var _textures: Array[Texture2D] = []
var _anim_timer: float = 0.0
var _anim_frame: int = 0


func activate(id: int, pos: Vector2, cfg: Dictionary, hp_mult: float, speed_mult: float, textures: Array[Texture2D]) -> void:
	sim_id = id
	active = true
	position = pos
	archetype_id = str(cfg.get("id", "void_mite"))
	archetype = str(cfg.get("archetype", "swarm"))
	ai_type = int(cfg.get("ai_type", 0))

	max_hp = float(cfg.get("hp", 18.0)) * hp_mult
	hp = max_hp
	base_speed = float(cfg.get("speed", 50.0)) * speed_mult
	current_speed = base_speed
	damage = float(cfg.get("damage", 7.0)) * (1.0 + (hp_mult - 1.0) * 0.25)
	armor = float(cfg.get("armor", 0.0))
	radius = float(cfg.get("radius", 6.0))
	xp_value = int(cfg.get("xp_value", 1))
	is_shielded = (archetype == "shielded")
	facing_x = 1.0

	slow_timer = 0.0
	slow_factor = 1.0
	stun_timer = 0.0
	bleed_timer = 0.0
	bleed_dps = 0.0
	armor_melt = 0.0
	hit_flash_timer = 0.0
	action_timer = randf_range(1.2, 2.8)

	_textures = textures
	_anim_timer = randf_range(0.0, 0.2)
	_anim_frame = 0
	if sprite and not _textures.is_empty():
		sprite.texture = _textures[0]
		sprite.modulate = Color.WHITE
	visible = true


func deactivate() -> void:
	active = false
	sim_id = -1
	visible = false


func get_effective_armor() -> float:
	return maxf(0.0, armor - armor_melt)


func get_effective_speed() -> float:
	if stun_timer > 0.0:
		return 0.0
	return base_speed * (slow_factor if slow_timer > 0.0 else 1.0)


func apply_status(status_name: String, duration: float, potency: float = 0.0) -> void:
	match status_name:
		"slow":
			slow_timer = maxf(slow_timer, duration)
			slow_factor = minf(slow_factor, clampf(1.0 - potency, 0.25, 1.0))
		"stun":
			stun_timer = maxf(stun_timer, duration)
		"bleed":
			bleed_timer = maxf(bleed_timer, duration)
			bleed_dps = maxf(bleed_dps, potency)
		"armor_melt":
			armor_melt = maxf(armor_melt, potency)


func trigger_hit_flash() -> void:
	hit_flash_timer = 0.11
	if sprite:
		sprite.modulate = Color(1.0, 0.45, 0.45, 1.0)


func step_visuals(delta: float) -> void:
	if hit_flash_timer > 0.0:
		hit_flash_timer = maxf(0.0, hit_flash_timer - delta)
		if hit_flash_timer <= 0.0 and sprite:
			if stun_timer > 0.0:
				sprite.modulate = Color(1.0, 0.9, 0.4, 1.0)
			elif slow_timer > 0.0:
				sprite.modulate = Color(0.55, 0.85, 1.0, 1.0)
			else:
				sprite.modulate = Color.WHITE

	if sprite:
		sprite.flip_h = facing_x < 0.0
		if _textures.size() > 1:
			_anim_timer += delta
			if _anim_timer >= 0.22:
				_anim_timer = 0.0
				_anim_frame = (_anim_frame + 1) % _textures.size()
				sprite.texture = _textures[_anim_frame]
