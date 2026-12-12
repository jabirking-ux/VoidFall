class_name SimBridge
extends Node
## Bridge between GDScript and the Rust VoidfallSim GDExtension.
## Automatically uses VoidfallSim when loaded, or falls back to a deterministic
## pure-GDScript simulation so gameplay and headless tests always work.

var _rust_sim: Object = null
var _using_rust: bool = false

# Pure-GDScript fallback state
var _arena_w: float = 1600.0
var _arena_h: float = 1600.0
var _cell_size: float = 48.0
var _enemies: Dictionary = {} # id -> Dictionary
var _projectiles: Dictionary = {} # id -> Dictionary
var _grid: Dictionary = {} # Vector2i -> Array[int]


func _init() -> void:
	if ClassDB.class_exists("VoidfallSim"):
		var inst: Variant = ClassDB.instantiate("VoidfallSim")
		if inst is Object:
			_rust_sim = inst
			_using_rust = true


func is_using_rust() -> bool:
	return _using_rust


static func load_texture_or_fallback(path: String, fallback_size: Vector2i = Vector2i(16, 16), fallback_color: Color = Color(0.616, 0.306, 0.867)) -> Texture2D:
	if path != "" and ResourceLoader.exists(path):
		var res: Resource = ResourceLoader.load(path)
		if res is Texture2D:
			return res
	if path != "" and path.ends_with(".svg") and FileAccess.file_exists(path):
		var bytes := FileAccess.get_file_as_bytes(path)
		if not bytes.is_empty():
			var svg_img := Image.new()
			if svg_img.load_svg_from_buffer(bytes, 1.0) == OK:
				return ImageTexture.create_from_image(svg_img)
	var img := Image.create(maxi(1, fallback_size.x), maxi(1, fallback_size.y), false, Image.FORMAT_RGBA8)
	img.fill(Color(0, 0, 0, 0))
	var w := img.get_width()
	var h := img.get_height()
	for y in range(h):
		for x in range(w):
			var is_border := (x == 0 or y == 0 or x == w - 1 or y == h - 1)
			img.set_pixel(x, y, Color(0.043, 0.035, 0.078, 1.0) if is_border else fallback_color)
	return ImageTexture.create_from_image(img)


func reset(arena_width: float, arena_height: float, cell_size: float) -> void:
	if _using_rust:
		_rust_sim.call("reset", arena_width, arena_height, cell_size)
		return
	_arena_w = arena_width
	_arena_h = arena_height
	_cell_size = maxf(16.0, cell_size)
	_enemies.clear()
	_projectiles.clear()
	_grid.clear()


func spawn_enemy(id: int, x: float, y: float, speed: float, radius: float, hp: float, armor: float, ai_type: int) -> void:
	if _using_rust:
		_rust_sim.call("spawn_enemy", id, x, y, speed, radius, hp, armor, ai_type)
		return
	_enemies[id] = {
		"id": id,
		"x": x,
		"y": y,
		"speed": speed,
		"radius": radius,
		"hp": hp,
		"armor": armor,
		"ai_type": ai_type,
		"facing_x": 1.0
	}


func remove_enemy(id: int) -> void:
	if _using_rust:
		_rust_sim.call("remove_enemy", id)
		return
	_enemies.erase(id)


func set_enemy_ai_state(id: int, ai_type: int, speed: float) -> void:
	if _using_rust:
		_rust_sim.call("set_enemy_ai_state", id, ai_type, speed)
		return
	if _enemies.has(id):
		_enemies[id]["ai_type"] = ai_type
		_enemies[id]["speed"] = speed


func step_enemies(delta: float, player_x: float, player_y: float) -> PackedFloat32Array:
	if _using_rust:
		return _rust_sim.call("step_enemies", delta, player_x, player_y)

	_rebuild_grid()
	var out := PackedFloat32Array()
	var ids := _enemies.keys()
	out.resize(ids.size() * 4)

	var idx := 0
	for id in ids:
		var e: Dictionary = _enemies[id]
		var ex: float = e["x"]
		var ey: float = e["y"]
		var spd: float = e["speed"]
		var rad: float = e["radius"]
		var ai: int = e["ai_type"]

		var dx := player_x - ex
		var dy := player_y - ey
		var dist_sq := dx * dx + dy * dy
		var dist := sqrt(dist_sq) if dist_sq > 0.0001 else 0.0001
		var dir_x := dx / dist
		var dir_y := dy / dist

		# Ranged / summoner enemies keep slight standoff distance
		if ai == 2 and dist < 110.0:
			dir_x = -dir_x * 0.45
			dir_y = -dir_y * 0.45
		elif ai == 4 and dist < 130.0:
			dir_x = -dir_x * 0.35
			dir_y = -dir_y * 0.35

		# Separation steering from spatial hash neighbors
		var sep_x := 0.0
		var sep_y := 0.0
		var cell := _to_cell(ex, ey)
		for oy in range(-1, 2):
			for ox in range(-1, 2):
				var key := Vector2i(cell.x + ox, cell.y + oy)
				if not _grid.has(key):
					continue
				for other_id in _grid[key]:
					if other_id == id:
						continue
					var o: Dictionary = _enemies[other_id]
					var sx := ex - float(o["x"])
					var sy := ey - float(o["y"])
					var min_sep := rad + float(o["radius"])
					var d2 := sx * sx + sy * sy
					if d2 > 0.0001 and d2 < min_sep * min_sep:
						var d := sqrt(d2)
						var push := (min_sep - d) / min_sep
						sep_x += (sx / d) * push * 1.4
						sep_y += (sy / d) * push * 1.4

		var vx := (dir_x + sep_x) * spd
		var vy := (dir_y + sep_y) * spd
		ex = clampf(ex + vx * delta, rad + 8.0, _arena_w - rad - 8.0)
		ey = clampf(ey + vy * delta, rad + 8.0, _arena_h - rad - 8.0)
		var facing_x := 1.0 if (player_x - ex) >= 0.0 else -1.0

		e["x"] = ex
		e["y"] = ey
		e["facing_x"] = facing_x

		out[idx] = float(id)
		out[idx + 1] = ex
		out[idx + 2] = ey
		out[idx + 3] = facing_x
		idx += 4

	return out


func query_nearest_enemy(x: float, y: float, max_radius: float) -> int:
	if _using_rust:
		return int(_rust_sim.call("query_nearest_enemy", x, y, max_radius))

	var best_id := -1
	var best_d2 := max_radius * max_radius
	for id in _enemies.keys():
		var e: Dictionary = _enemies[id]
		var dx := float(e["x"]) - x
		var dy := float(e["y"]) - y
		var d2 := dx * dx + dy * dy
		if d2 <= best_d2:
			best_d2 = d2
			best_id = int(id)
	return best_id


func query_enemies_in_radius(x: float, y: float, radius: float) -> PackedInt32Array:
	if _using_rust:
		return _rust_sim.call("query_enemies_in_radius", x, y, radius)

	var result := PackedInt32Array()
	var r2 := radius * radius
	for id in _enemies.keys():
		var e: Dictionary = _enemies[id]
		var dx := float(e["x"]) - x
		var dy := float(e["y"]) - y
		if dx * dx + dy * dy <= r2:
			result.append(int(id))
	return result


func spawn_projectile(id: int, x: float, y: float, vx: float, vy: float, radius: float, damage: float, pierce: int, lifetime: float, homing_strength: float) -> void:
	if _using_rust:
		_rust_sim.call("spawn_projectile", id, x, y, vx, vy, radius, damage, pierce, lifetime, homing_strength)
		return
	_projectiles[id] = {
		"id": id,
		"x": x,
		"y": y,
		"vx": vx,
		"vy": vy,
		"radius": radius,
		"damage": damage,
		"pierce": pierce,
		"lifetime": lifetime,
		"homing": homing_strength,
		"hit_ids": {}
	}


func step_projectiles(delta: float) -> Dictionary:
	if _using_rust:
		return _rust_sim.call("step_projectiles", delta)

	var positions := PackedFloat32Array()
	var hits := PackedInt32Array()
	var expired := PackedInt32Array()
	var to_remove: Array[int] = []

	for pid in _projectiles.keys():
		var p: Dictionary = _projectiles[pid]
		p["lifetime"] = float(p["lifetime"]) - delta
		if float(p["lifetime"]) <= 0.0:
			expired.append(int(pid))
			to_remove.append(int(pid))
			continue

		var px: float = p["x"]
		var py: float = p["y"]
		var vx: float = p["vx"]
		var vy: float = p["vy"]
		var homing: float = p["homing"]

		if homing > 0.0 and not _enemies.is_empty():
			var target_id := query_nearest_enemy(px, py, 240.0)
			if target_id != -1 and _enemies.has(target_id):
				var target: Dictionary = _enemies[target_id]
				var spd := sqrt(vx * vx + vy * vy)
				if spd > 0.01:
					var desired := Vector2(float(target["x"]) - px, float(target["y"]) - py).normalized() * spd
					var cur := Vector2(vx, vy).lerp(desired, clampf(homing * delta, 0.0, 1.0))
					cur = cur.normalized() * spd
					vx = cur.x
					vy = cur.y
					p["vx"] = vx
					p["vy"] = vy

		px += vx * delta
		py += vy * delta
		p["x"] = px
		p["y"] = py

		if px < 0.0 or px > _arena_w or py < 0.0 or py > _arena_h:
			expired.append(int(pid))
			to_remove.append(int(pid))
			continue

		var prad: float = p["radius"]
		var hit_map: Dictionary = p["hit_ids"]
		var removed := false
		for eid in _enemies.keys():
			if hit_map.has(eid):
				continue
			var e: Dictionary = _enemies[eid]
			var dx := float(e["x"]) - px
			var dy := float(e["y"]) - py
			var rsum := prad + float(e["radius"])
			if dx * dx + dy * dy <= rsum * rsum:
				hit_map[eid] = true
				hits.append(int(pid))
				hits.append(int(eid))
				p["pierce"] = int(p["pierce"]) - 1
				if int(p["pierce"]) <= 0:
					expired.append(int(pid))
					to_remove.append(int(pid))
					removed = true
					break

		if not removed:
			positions.append(float(pid))
			positions.append(px)
			positions.append(py)

	for pid in to_remove:
		_projectiles.erase(pid)

	return {
		"positions": positions,
		"hits": hits,
		"expired": expired
	}


func compute_damage(base_damage: float, crit_chance: float, crit_mult: float, target_armor: float, is_shielded: bool, hit_from_front: bool) -> Dictionary:
	if _using_rust:
		return _rust_sim.call("compute_damage", base_damage, crit_chance, crit_mult, target_armor, is_shielded, hit_from_front)

	var is_crit := randf() < crit_chance
	var dmg := base_damage * (crit_mult if is_crit else 1.0)
	if is_shielded and hit_from_front:
		dmg *= 0.35
	dmg = maxf(1.0, dmg - target_armor)
	return {
		"damage": dmg,
		"is_crit": is_crit
	}


func generate_arena(seed_val: int, biome_id: String, width_tiles: int, height_tiles: int) -> Dictionary:
	if _using_rust:
		return _rust_sim.call("generate_arena", seed_val, biome_id, width_tiles, height_tiles)

	var rng := RandomNumberGenerator.new()
	rng.seed = seed_val
	var tiles := PackedInt32Array()
	tiles.resize(width_tiles * height_tiles)
	for i in range(tiles.size()):
		tiles[i] = rng.randi_range(0, 3)

	var center := Vector2(width_tiles * 8.0, height_tiles * 8.0)
	var obstacles: Array[Dictionary] = []
	var hazards: Array[Dictionary] = []
	var decorations: Array[Dictionary] = []
	var spawn_points := PackedVector2Array()

	var obstacle_count := 24
	for _i in range(obstacle_count):
		var ox := rng.randf_range(96.0, width_tiles * 16.0 - 96.0)
		var oy := rng.randf_range(96.0, height_tiles * 16.0 - 96.0)
		var pos := Vector2(ox, oy)
		if pos.distance_to(center) < 140.0:
			continue
		obstacles.append({"x": ox, "y": oy, "radius": 14.0, "type": biome_id})

	var hazard_count := 16
	for _i in range(hazard_count):
		var hx := rng.randf_range(80.0, width_tiles * 16.0 - 80.0)
		var hy := rng.randf_range(80.0, height_tiles * 16.0 - 80.0)
		var pos := Vector2(hx, hy)
		if pos.distance_to(center) < 120.0:
			continue
		hazards.append({"x": hx, "y": hy, "radius": 10.0, "dps": 6.0})

	var deco_count := 40
	for _i in range(deco_count):
		decorations.append({
			"x": rng.randf_range(32.0, width_tiles * 16.0 - 32.0),
			"y": rng.randf_range(32.0, height_tiles * 16.0 - 32.0),
			"variant": rng.randi_range(0, 2)
		})

	for angle_idx in range(12):
		var ang := float(angle_idx) * (TAU / 12.0)
		spawn_points.append(center + Vector2(cos(ang), sin(ang)) * 320.0)

	return {
		"tiles": tiles,
		"obstacles": obstacles,
		"hazards": hazards,
		"decorations": decorations,
		"spawn_points": spawn_points
	}


func evaluate_wave(elapsed_sec: float, active_enemies: int, max_enemies: int) -> Dictionary:
	if _using_rust:
		return _rust_sim.call("evaluate_wave", elapsed_sec, active_enemies, max_enemies)

	var minutes := elapsed_sec / 60.0
	var target_density := clampi(int(12.0 + minutes * 14.0), 8, max_enemies)
	var spawn_count := clampi(target_density - active_enemies, 0, 8)
	var elite_chance := clampf((minutes - 2.5) * 0.04, 0.0, 0.25)
	var hp_mult := 1.0 + minutes * 0.22 + pow(minutes, 1.4) * 0.06
	var speed_mult := 1.0 + minf(0.45, minutes * 0.04)

	var boss_trigger := ""
	if elapsed_sec >= 600.0:
		boss_trigger = "archon_of_ashes"
	elif elapsed_sec >= 360.0:
		boss_trigger = "void_harbinger_2"
	elif elapsed_sec >= 180.0:
		boss_trigger = "void_harbinger_1"

	return {
		"spawn_count": spawn_count,
		"elite_chance": elite_chance,
		"hp_mult": hp_mult,
		"speed_mult": speed_mult,
		"boss_trigger": boss_trigger
	}


func _to_cell(x: float, y: float) -> Vector2i:
	return Vector2i(int(floor(x / _cell_size)), int(floor(y / _cell_size)))


func _rebuild_grid() -> void:
	_grid.clear()
	for id in _enemies.keys():
		var e: Dictionary = _enemies[id]
		var c := _to_cell(float(e["x"]), float(e["y"]))
		if not _grid.has(c):
			_grid[c] = []
		_grid[c].append(id)
