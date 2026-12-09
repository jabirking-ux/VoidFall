class_name WeaponInstance
extends RefCounted
## Runtime state and stat scaling for a single equipped weapon or evolution.

var id: String = ""
var config: Dictionary = {}
var level: int = 1
var is_evolved: bool = false
var cooldown_timer: float = 0.0


func _init(weapon_id: String, cfg: Dictionary, evolved: bool = false) -> void:
	id = weapon_id
	config = cfg
	is_evolved = evolved
	level = int(cfg.get("max_level", 5)) if evolved else 1
	cooldown_timer = 0.0


func get_max_level() -> int:
	return int(config.get("max_level", 5))


func can_level_up() -> bool:
	return not is_evolved and level < get_max_level()


func get_damage(might: float) -> float:
	var base := float(config.get("base_damage", 15.0))
	var lvl_mult := 1.0 if is_evolved else (1.0 + float(level - 1) * 0.22)
	return base * lvl_mult * might


func get_cooldown(cooldown_mult: float) -> float:
	var base := float(config.get("cooldown", 1.0))
	var lvl_scale := 1.0 if is_evolved else maxf(0.65, 1.0 - float(level - 1) * 0.06)
	return maxf(0.15, base * lvl_scale * cooldown_mult)


func get_range(area_mult: float) -> float:
	var base := float(config.get("range", 60.0))
	var lvl_scale := 1.0 if is_evolved else (1.0 + float(level - 1) * 0.10)
	return base * lvl_scale * area_mult


func get_projectile_count() -> int:
	var base := int(config.get("projectiles", 1))
	if is_evolved:
		return base
	var bonus := 0
	if id == "orbiting_sigils" and level >= 2:
		bonus += 2
	if level >= 3:
		bonus += 1
	if level >= 5:
		bonus += 1
	return base + bonus


func get_pierce() -> int:
	var base := int(config.get("pierce", 1))
	if is_evolved:
		return base
	if base >= 99:
		return base
	return base + int(floor(float(level - 1) / 2.0))


func get_speed() -> float:
	return float(config.get("speed", 180.0))


func get_homing() -> float:
	return float(config.get("homing", 0.0))
