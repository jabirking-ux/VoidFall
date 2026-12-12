class_name OriginXController
extends BossController
## Dedicated controller for the Origin X Majin boss encounter.

var _origin_intro_playing: bool = false
var _origin_intro_timer: float = 0.0
var _origin_aura: Sprite2D = null


func _is_majin_boss() -> bool:
	return true


func _uses_generic_phase2_minions() -> bool:
	return false


func _should_start_boss_ambient_music() -> bool:
	return false


func _get_base_sprite_scale() -> Vector2:
	return Vector2(1.12, 1.12)


func _get_base_sprite_modulate() -> Color:
	return Color.WHITE


func _is_intro_locked() -> bool:
	return _origin_intro_playing


func _get_boss_proj_svg() -> String:
	return "res://assets/svg/projectiles/majin_origin_x_shard.svg"


func _get_boss_ability_svg() -> String:
	return "res://assets/svg/effects/majin_origin_flash.svg"


func _get_majin_clone_svg() -> String:
	return "res://assets/svg/enemies/majin_origin_x_walk_0.svg"


func _get_majin_idle_svg() -> String:
	return "res://assets/svg/enemies/majin_origin_x_idle_0.svg"


func _get_majin_choir_svg() -> String:
	return "res://assets/svg/enemies/majin_origin_x_walk_0.svg"


func _get_majin_roll_svg() -> String:
	return "res://assets/svg/enemies/majin_origin_x_roll.svg"


func _get_majin_clone_modulate() -> Color:
	return Color(0.85, 0.95, 1.0, 0.85)


func _get_majin_ring_color() -> Color:
	return Color(0.30, 0.85, 1.0, 0.90)


func _get_majin_clone_pop_ring_color() -> Color:
	return Color(0.35, 0.88, 1.0, 0.92)


func _get_majin_afterimage_modulate(prog: float) -> Color:
	return Color(0.55 + prog * 0.45, 0.82 + prog * 0.18, 1.0, 0.88)


func _get_majin_afterimage_draw_colors(prog: float) -> Array[Color]:
	return [
		Color(0.24, 0.65, 1.0, 0.14 + prog * 0.18),
		Color(0.45, 0.90, 1.0, 0.90)
	]


func _get_majin_telegraph_colors(progress: float) -> Array[Color]:
	return [
		Color(0.12, 0.32, 0.92, 0.22 + progress * 0.28),
		Color(0.45, 0.90, 1.0, 0.95)
	]


func _get_majin_quote_text(quote_key: String) -> String:
	match quote_key:
		"clones":
			return "ORIGIN X MAJIN: FUN IS ETERNAL!"
		"void":
			return "ORIGIN X MAJIN: [ENDLESS_VOID] > NO_ESCAPE()"
		"chart":
			return "ORIGIN X MAJIN: [ENDLESS_CHART] > ♪ ♫ ♪"
		"sega":
			return "ORIGIN X MAJIN: ∞ BEYOND INFINITY ∞"
		_:
			return "ORIGIN X MAJIN: BEYOND INFINITY..."


func _get_majin_quote_svg_path(quote_key: String) -> String:
	match quote_key:
		"void":
			return "res://assets/svg/ui/majin_quote_endless_void.svg"
		"chart":
			return "res://assets/svg/ui/majin_quote_endless_chart.svg"
		_:
			return "res://assets/svg/ui/majin_quote_origin_x.svg"


func _load_boss_textures(_sprite_base: String, _fallback_col: Color) -> void:
	_textures.clear()
	_texture_paths.clear()
	var origin_fallback := Color(0.08, 0.14, 0.36)
	for suffix: String in ["_idle_0.svg", "_walk_0.svg", "_walk_1.svg", "_walk_2.svg", "_walk_3.svg"]:
		var path: String = "res://assets/svg/enemies/majin_origin_x" + suffix
		if FileAccess.file_exists(path) or ResourceLoader.exists(path):
			_textures.append(_load_svg_texture(path, 0.5, origin_fallback))
			_texture_paths.append(path)
	if _textures.is_empty():
		var fallback_path := "res://assets/svg/enemies/majin_origin_x_idle_0.svg"
		_textures.append(_load_svg_texture(fallback_path, 0.5, origin_fallback))
		_texture_paths.append(fallback_path)


func _on_boss_setup_complete() -> void:
	_start_origin_x_intro()


func _spawn_origin_x_aura() -> void:
	if _origin_aura != null and is_instance_valid(_origin_aura):
		return
	var aura_tex := _load_svg_texture("res://assets/svg/effects/majin_origin_aura.svg", 0.72, Color(0.18, 0.42, 0.96))
	if aura_tex == null:
		return
	_origin_aura = Sprite2D.new()
	_origin_aura.texture = aura_tex
	_origin_aura.z_index = -1
	_origin_aura.modulate = Color(1.0, 1.0, 1.0, 0.88)
	add_child(_origin_aura)


func _start_origin_x_intro() -> void:
	_origin_intro_playing = false
	_origin_intro_timer = 0.0
	if _origin_aura != null and is_instance_valid(_origin_aura):
		_origin_aura.queue_free()
	_origin_aura = null

	GameState.boss_defeated.emit("ORIGIN X MAJIN: BEYOND INFINITY...")
	if is_inside_tree():
		_show_majin_quote_svg("res://assets/svg/ui/majin_quote_origin_x.svg")

	if is_instance_valid(player) and player.has_method("trigger_screen_shake"):
		player.trigger_screen_shake(10.0, 0.70)

	if not is_inside_tree() or DisplayServer.get_name() == "headless":
		_complete_origin_x_reveal()
		return

	_origin_intro_playing = true
	_origin_intro_timer = 0.85

	if get_parent() != null:
		var charge_sp := Sprite2D.new()
		charge_sp.texture = _load_svg_texture("res://assets/svg/effects/majin_origin_charge.svg", 1.0, Color(0.15, 0.35, 0.95))
		charge_sp.position = position
		charge_sp.scale = Vector2(3.1, 3.1)
		charge_sp.modulate = Color(1.0, 1.0, 1.0, 0.0)
		charge_sp.z_index = 6
		get_parent().add_child(charge_sp)
		_majin_fx_sprites.append(charge_sp)
		var ctw := charge_sp.create_tween()
		ctw.tween_property(charge_sp, "modulate:a", 0.95, 0.14)
		ctw.parallel().tween_property(charge_sp, "scale", Vector2(0.45, 0.45), 0.56).set_ease(Tween.EASE_IN)
		ctw.parallel().tween_property(charge_sp, "rotation", TAU * 1.5, 0.56)
		ctw.tween_property(charge_sp, "modulate:a", 0.0, 0.10)
		ctw.tween_callback(func() -> void:
			_majin_fx_sprites.erase(charge_sp)
			if is_instance_valid(charge_sp):
				charge_sp.queue_free()
		)

	_majin_rings.append({
		"pos": position,
		"radius": 6.0,
		"max_radius": 78.0,
		"life": 0.34,
		"max_life": 0.34,
		"color": Color(0.14, 0.34, 0.96, 0.90)
	})

	var seq := create_tween()
	seq.tween_interval(0.22)
	seq.tween_callback(func() -> void:
		if is_dead:
			return
		_majin_rings.append({
			"pos": position,
			"radius": 6.0,
			"max_radius": 96.0,
			"life": 0.34,
			"max_life": 0.34,
			"color": Color(0.65, 0.90, 1.0, 0.92)
		})
	)
	seq.tween_interval(0.34)
	seq.tween_callback(func() -> void:
		_complete_origin_x_reveal()
		_attack_timer = 0.55
	)


func _complete_origin_x_reveal() -> void:
	if is_dead:
		return
	if sprite:
		sprite.position = Vector2.ZERO
		if not _textures.is_empty():
			sprite.texture = _textures[0]
		sprite.modulate = Color.WHITE
		if is_inside_tree() and DisplayServer.get_name() != "headless":
			sprite.scale = Vector2(1.48, 1.48)
			var reveal_tw := sprite.create_tween()
			reveal_tw.tween_property(sprite, "scale", _get_base_sprite_scale(), 0.26).set_ease(Tween.EASE_OUT)
		else:
			sprite.scale = _get_base_sprite_scale()

	_spawn_origin_x_aura()
	_spawn_origin_x_flash_burst(12, 185.0)


func _spawn_origin_x_flash_burst(burst_count: int, proj_speed: float) -> void:
	_majin_rings.append({
		"pos": position,
		"radius": 10.0,
		"max_radius": 120.0,
		"life": 0.45,
		"max_life": 0.45,
		"color": Color(0.92, 0.98, 1.0, 0.98)
	})
	_majin_rings.append({
		"pos": position,
		"radius": 8.0,
		"max_radius": 165.0,
		"life": 0.52,
		"max_life": 0.52,
		"color": Color(0.24, 0.68, 1.0, 0.92)
	})
	_majin_rings.append({
		"pos": position,
		"radius": 6.0,
		"max_radius": 205.0,
		"life": 0.60,
		"max_life": 0.60,
		"color": Color(0.10, 0.22, 0.85, 0.85)
	})

	if get_parent() != null:
		var flash_sp := Sprite2D.new()
		flash_sp.texture = _load_svg_texture("res://assets/svg/effects/majin_origin_flash.svg", 1.0, Color(0.75, 0.92, 1.0))
		flash_sp.position = position
		flash_sp.scale = Vector2(0.45, 0.45)
		flash_sp.modulate = Color(1.0, 1.0, 1.0, 0.98)
		flash_sp.z_index = 8
		get_parent().add_child(flash_sp)
		_majin_fx_sprites.append(flash_sp)
		if is_inside_tree():
			var ftw := flash_sp.create_tween()
			ftw.set_parallel(true)
			ftw.tween_property(flash_sp, "scale", Vector2(4.4, 4.4), 0.42).set_ease(Tween.EASE_OUT)
			ftw.tween_property(flash_sp, "modulate:a", 0.0, 0.42)
			ftw.chain().tween_callback(func() -> void:
				_majin_fx_sprites.erase(flash_sp)
				if is_instance_valid(flash_sp):
					flash_sp.queue_free()
			)

	if is_instance_valid(player) and player.has_method("trigger_screen_shake"):
		player.trigger_screen_shake(14.0, 0.35)
	AudioManager.play_sfx("explosion")

	if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
		for i in range(burst_count):
			var ang := (TAU / float(burst_count)) * float(i)
			var proj_svg := "res://assets/svg/projectiles/majin_origin_x_shard.svg" if i % 2 == 0 else "res://assets/svg/projectiles/majin_ring_saw.svg"
			enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang) * proj_speed, damage * 0.78, proj_svg)


func get_attack_patterns() -> Array[String]:
	var patterns: Array[String] = [
		"origin_x_singularity",
		"infinite_clones",
		"double_vision_swap",
		"spin_roll",
		"encore_laser_cross",
		"clone_ambush_ring",
		"clone_choir_barrage",
		"sega_screen_flash",
		"sonic_cd_warp",
		"eternal_laugh_ring",
		"musical_note_barrage",
		"fun_is_infinite_stare",
	]
	if phase >= 2:
		patterns.append("origin_x_rift_blitz")
	return patterns


func _start_telegraph_for_pattern(pattern: String) -> void:
	match pattern:
		"origin_x_singularity":
			var x_pts: Array[Vector2] = []
			for deg in [45.0, 135.0, 225.0, 315.0]:
				var p := player.global_position + Vector2.from_angle(deg_to_rad(deg)) * 105.0
				p.x = clampf(p.x, 32.0, ARENA_SIZE - 32.0)
				p.y = clampf(p.y, 32.0, ARENA_SIZE - 32.0)
				x_pts.append(p)
			_active_telegraph = {
				"type": "origin_x_singularity",
				"timer": 0.44 if phase == 1 else 0.34,
				"max_timer": 0.44 if phase == 1 else 0.34,
				"target_pos": player.global_position,
				"points": x_pts,
				"radius": 58.0
			}
			queue_redraw()
		"origin_x_rift_blitz":
			var offset := position - player.global_position
			var dist := clampf(offset.length(), 90.0, 140.0)
			var opp_dir := (-offset.normalized()) if offset.length() > 8.0 else Vector2.from_angle(randf() * TAU)
			var blink_pos := player.global_position + opp_dir * dist
			blink_pos.x = clampf(blink_pos.x, radius + 16.0, ARENA_SIZE - radius - 16.0)
			blink_pos.y = clampf(blink_pos.y, radius + 16.0, ARENA_SIZE - radius - 16.0)
			_active_telegraph = {
				"type": "origin_x_rift_blitz",
				"timer": 0.32,
				"max_timer": 0.32,
				"target_pos": blink_pos,
				"radius": 44.0
			}
			queue_redraw()
		_:
			super._start_telegraph_for_pattern(pattern)


func _execute_telegraph_pattern(t_type: String, saved: Dictionary) -> void:
	match t_type:
		"origin_x_singularity":
			GameState.boss_defeated.emit("ORIGIN X MAJIN: [SINGULARITY_X] > BEYOND INFINITY!")
			_show_majin_quote_svg("res://assets/svg/ui/majin_quote_origin_x.svg")
			var target_p: Vector2 = saved.get("target_pos", player.global_position if is_instance_valid(player) else position)
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_origin_x_cross.svg", position, 0.70, 2.8, 0.44)
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_origin_flash.svg", target_p, 0.45, 2.2, 0.36)
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				for deg in [45.0, 135.0, 225.0, 315.0]:
					var dir := Vector2.from_angle(deg_to_rad(deg))
					for k in range(3):
						enemy_manager.spawn_enemy_projectile(position, dir * (185.0 + 40.0 * float(k)), damage * 0.72, "res://assets/svg/projectiles/majin_origin_x_shard.svg")
				if phase >= 2:
					for deg in [0.0, 90.0, 180.0, 270.0]:
						enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(deg_to_rad(deg)) * 215.0, damage * 0.68, "res://assets/svg/projectiles/majin_stare_orb.svg")
			var x_pts: Array = saved.get("points", [])
			for p in x_pts:
				_spawn_majin_clone(p as Vector2, _get_majin_clone_svg(), _get_majin_clone_modulate(), 1.20, 165.0 if phase == 1 else 190.0, _get_majin_ring_color())
			_majin_rings.append({
				"pos": position,
				"radius": 10.0,
				"max_radius": 115.0,
				"life": 0.36,
				"max_life": 0.36,
				"color": Color(0.35, 0.90, 1.0, 0.95)
			})
			if is_instance_valid(player) and player.has_method("trigger_screen_shake"):
				player.trigger_screen_shake(7.0, 0.25)
			AudioManager.play_sfx("explosion")
			_attack_timer = 1.65 if phase == 1 else 1.25
		"origin_x_rift_blitz":
			GameState.boss_defeated.emit("ORIGIN X MAJIN: [RIFT_BLITZ] > NO_ESCAPE()")
			var old_pos := position
			position = saved.get("target_pos", position)
			_clamp_pos()
			if sprite and is_instance_valid(player):
				sprite.flip_h = (player.global_position.x - position.x) < 0.0
			var grin_tex := _load_svg_texture(_get_majin_idle_svg(), 0.5, Color(0.08, 0.14, 0.36))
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
				"timer": 0.55,
				"max_timer": 0.55,
				"sprite": after_sp
			})
			_spawn_majin_effect_sprite("res://assets/svg/effects/majin_origin_x_cross.svg", position, 0.6, 2.3, 0.36)
			if enemy_manager and enemy_manager.has_method("spawn_enemy_projectile"):
				for i in range(8):
					var ang := (TAU / 8.0) * float(i)
					enemy_manager.spawn_enemy_projectile(position, Vector2.from_angle(ang) * 210.0, damage * 0.70, "res://assets/svg/projectiles/majin_origin_x_shard.svg")
			for side_deg in [-60.0, 60.0]:
				var c_dir := (player.global_position - position).normalized().rotated(deg_to_rad(side_deg)) if is_instance_valid(player) else Vector2.from_angle(deg_to_rad(side_deg))
				var c_pos := position + c_dir * 52.0
				c_pos.x = clampf(c_pos.x, 32.0, ARENA_SIZE - 32.0)
				c_pos.y = clampf(c_pos.y, 32.0, ARENA_SIZE - 32.0)
				_spawn_majin_clone(c_pos, _get_majin_clone_svg(), _get_majin_clone_modulate(), 1.15, 175.0, _get_majin_ring_color())
			AudioManager.play_sfx("dash")
			_attack_timer = 1.25
		_:
			super._execute_telegraph_pattern(t_type, saved)


func _trigger_phase_2_evolution() -> void:
	phase = 2
	speed *= 1.15
	damage *= 1.12
	hp = maxf(hp, max_hp * 0.60)
	_hit_flash_timer = 0.0
	_active_telegraph.clear()
	_dash_timer = 0.0
	_majin_note_beats_left = 0
	_majin_spiral_beats_left = 0
	queue_redraw()
	GameState.boss_hp_changed.emit(hp, max_hp)
	GameState.boss_defeated.emit("ORIGIN X MAJIN: [OVERDRIVE] > FUN IS ETERNAL!")
	AudioManager.play_sfx("boss_spawn")
	if is_inside_tree():
		_show_majin_quote_svg("res://assets/svg/ui/majin_quote_origin_x.svg")
	if sprite:
		sprite.modulate = Color.WHITE
		if is_inside_tree() and DisplayServer.get_name() != "headless":
			sprite.scale = Vector2(1.42, 1.42)
			var tw := sprite.create_tween()
			tw.tween_property(sprite, "scale", _get_base_sprite_scale(), 0.24).set_ease(Tween.EASE_OUT)
		else:
			sprite.scale = _get_base_sprite_scale()
	_spawn_origin_x_aura()
	_spawn_origin_x_flash_burst(16, 205.0)
	_attack_timer = 0.60


func _step_majin_effects(delta: float) -> void:
	if _origin_intro_playing:
		_origin_intro_timer = maxf(0.0, _origin_intro_timer - delta)
		if sprite:
			sprite.position = Vector2(randf_range(-2.5, 2.5), randf_range(-2.5, 2.5))
		if _origin_intro_timer <= 0.0:
			_origin_intro_playing = false
			if sprite:
				sprite.position = Vector2.ZERO
		queue_redraw()
	if _origin_aura != null and is_instance_valid(_origin_aura):
		_origin_aura.rotation += delta * 1.85
		var pulse := 1.0 + 0.08 * sin(float(Time.get_ticks_msec()) * 0.008)
		_origin_aura.scale = Vector2(pulse, pulse)
	super._step_majin_effects(delta)


func _cleanup_majin_fx() -> void:
	_origin_intro_playing = false
	_origin_intro_timer = 0.0
	if _origin_aura != null and is_instance_valid(_origin_aura):
		_origin_aura.queue_free()
	_origin_aura = null
	super._cleanup_majin_fx()


func _draw() -> void:
	super._draw()
	if _active_telegraph.is_empty():
		return
	var t_type: String = _active_telegraph["type"]
	var progress := 1.0 - clampf(float(_active_telegraph["timer"]) / float(_active_telegraph["max_timer"]), 0.0, 1.0)
	var fill_col := Color(0.12, 0.32, 0.92, 0.22 + progress * 0.28)
	var border_col := Color(0.45, 0.90, 1.0, 0.95)
	match t_type:
		"origin_x_singularity":
			var rad: float = _active_telegraph["radius"]
			draw_arc(Vector2.ZERO, rad * (0.65 + progress * 0.35), 0.0, TAU, 32, border_col, 2.2)
			for deg in [45.0, 135.0, 225.0, 315.0]:
				var dir := Vector2.from_angle(deg_to_rad(deg))
				draw_line(Vector2.ZERO, dir * (rad * 1.35), border_col, 2.2)
			for p in _active_telegraph.get("points", []):
				var lp := to_local(p as Vector2)
				draw_circle(lp, 22.0 * progress, fill_col)
				draw_arc(lp, 22.0, 0.0, TAU, 20, border_col, 1.6)
		"origin_x_rift_blitz":
			var target_local := to_local(_active_telegraph["target_pos"] as Vector2)
			var rad: float = _active_telegraph["radius"]
			draw_line(Vector2.ZERO, target_local, border_col, 2.2)
			draw_circle(target_local, rad * progress, fill_col)
			draw_arc(target_local, rad, 0.0, TAU, 28, border_col, 2.0)
