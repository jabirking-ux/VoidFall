extends SceneTree
## Headless integration & verification test suite for VOIDFALL.
## Run with: godot --headless --path . --script res://tests/godot/run_tests.gd --quit

var _passed: int = 0
var _failed: int = 0


func _init() -> void:
	call_deferred("_run_all")


func _assert(cond: bool, msg: String) -> void:
	if cond:
		_passed += 1
		print("[PASS] %s" % msg)
	else:
		_failed += 1
		push_error("[FAIL] %s" % msg)


func _run_all() -> void:
	print("=== VOIDFALL Headless Test Suite ===")
	await process_frame

	_test_autoloads()
	_test_sim_bridge()
	_test_save_manager()
	_test_scenes_load()
	_test_arena_run_integration()

	print("=== Summary: %d passed, %d failed ===" % [_passed, _failed])
	if _failed > 0:
		quit(1)
	else:
		quit(0)


func _test_autoloads() -> void:
	var dr := root.get_node_or_null("DataRegistry")
	_assert(dr != null, "DataRegistry autoload exists")
	if dr != null:
		_assert(dr.characters.size() >= 3, "DataRegistry loaded >= 3 characters")
		_assert(dr.weapons.size() >= 8, "DataRegistry loaded >= 8 weapons")
		_assert(dr.evolutions.size() >= 5, "DataRegistry loaded >= 5 evolutions")
		_assert(dr.passives.size() >= 8, "DataRegistry loaded >= 8 passives")
		_assert(dr.enemies.size() >= 10, "DataRegistry loaded >= 10 enemies/bosses")
		_assert(dr.stages.size() >= 3, "DataRegistry loaded >= 3 stages")

	var gs := root.get_node_or_null("GameState")
	_assert(gs != null, "GameState autoload exists")
	var sm := root.get_node_or_null("SaveManager")
	_assert(sm != null, "SaveManager autoload exists")
	var am := root.get_node_or_null("AudioManager")
	_assert(am != null, "AudioManager autoload exists")


func _test_sim_bridge() -> void:
	var sim := SimBridge.new()
	_assert(sim != null, "SimBridge instantiated")
	print("SimBridge using Rust GDExtension: %s" % str(sim.is_using_rust()))
	_assert(sim.is_using_rust(), "VoidfallSim Rust GDExtension is loaded and active")

	sim.reset(1600.0, 1600.0, 48.0)
	sim.spawn_enemy(1, 700.0, 800.0, 50.0, 6.0, 20.0, 0.0, 0)
	sim.spawn_enemy(2, 720.0, 800.0, 50.0, 6.0, 20.0, 0.0, 0)
	var nearest := sim.query_nearest_enemy(705.0, 800.0, 100.0)
	_assert(nearest == 1, "query_nearest_enemy returns id 1")

	var in_rad := sim.query_enemies_in_radius(710.0, 800.0, 50.0)
	_assert(in_rad.size() == 2, "query_enemies_in_radius finds 2 enemies")

	var stepped := sim.step_enemies(0.1, 800.0, 800.0)
	_assert(stepped.size() == 8, "step_enemies returns 2 enemies * 4 floats = 8")

	sim.spawn_projectile(10, 790.0, 800.0, -200.0, 0.0, 6.0, 15.0, 1, 2.0, 0.0)
	var proj_res := sim.step_projectiles(0.1)
	_assert(proj_res.has("positions") and proj_res.has("hits") and proj_res.has("expired"), "step_projectiles returns expected dictionary")

	var dmg := sim.compute_damage(20.0, 0.0, 2.0, 2.0, false, false)
	_assert(is_equal_approx(float(dmg.get("damage", 0.0)), 18.0), "compute_damage applies armor correctly (20 - 2 = 18)")

	var arena := sim.generate_arena(42, "forgotten_forest", 100, 100)
	_assert(arena.has("obstacles") and arena.has("spawn_points"), "generate_arena returns obstacles and spawn_points")

	var wave := sim.evaluate_wave(180.0, 10, 300)
	_assert(wave.get("boss_trigger", "") == "void_harbinger", "evaluate_wave triggers void_harbinger at 180s")

	# Stress test: 400 enemies + 1000 projectiles
	sim.reset(1600.0, 1600.0, 48.0)
	for i in range(400):
		sim.spawn_enemy(i + 1, float((i % 20) * 60 + 100), float((i / 20) * 60 + 100), 50.0, 6.0, 30.0, 0.0, 0)
	for j in range(1000):
		sim.spawn_projectile(j + 1, 800.0, 800.0, cos(float(j)) * 180.0, sin(float(j)) * 180.0, 4.0, 10.0, 1, 2.0, 0.0)
	var t0 := Time.get_ticks_usec()
	sim.step_enemies(0.016, 800.0, 800.0)
	sim.step_projectiles(0.016)
	var dt_us := Time.get_ticks_usec() - t0
	print("Stress step (400 enemies + 1000 projectiles): %d us" % dt_us)
	_assert(dt_us < 16000, "Stress step completes well under 16ms frame budget")


func _test_save_manager() -> void:
	var sm := root.get_node("SaveManager")
	var orig_shards: int = sm.get_shards()
	sm.data["void_shards"] = orig_shards + 50
	sm.write_save()
	sm.load_save()
	_assert(sm.get_shards() == orig_shards + 50, "SaveManager persists and reloads void_shards")
	sm.data["void_shards"] = orig_shards
	sm.write_save()


func _test_scenes_load() -> void:
	var scenes := [
		"res://scenes/main/main_menu.tscn",
		"res://scenes/main/arena_run.tscn",
		"res://scenes/player/player.tscn",
		"res://scenes/enemies/enemy_base.tscn",
		"res://scenes/enemies/boss_base.tscn",
		"res://scenes/ui/hud.tscn",
		"res://scenes/ui/upgrade_modal.tscn",
		"res://scenes/ui/pause_menu.tscn",
		"res://scenes/ui/character_select.tscn",
		"res://scenes/ui/settings_menu.tscn",
		"res://scenes/ui/progression_menu.tscn",
		"res://scenes/ui/results_screen.tscn"
	]
	for path in scenes:
		var packed := ResourceLoader.load(path) as PackedScene
		_assert(packed != null, "Scene loads: %s" % path)
		if packed != null:
			var inst := packed.instantiate()
			_assert(inst != null, "Scene instantiates: %s" % path)
			if inst != null:
				inst.free()


func _test_arena_run_integration() -> void:
	var gs := root.get_node("GameState")
	gs.start_new_run("vael", "forgotten_forest")
	var packed := ResourceLoader.load("res://scenes/main/arena_run.tscn") as PackedScene
	var arena := packed.instantiate()
	root.add_child(arena)
	await process_frame
	await process_frame
	_assert(arena.get_node_or_null("Player") != null, "ArenaRun has Player")
	_assert(arena.get_node_or_null("WeaponManager") != null, "ArenaRun has WeaponManager")
	_assert(arena.get_node_or_null("EnemyManager") != null, "ArenaRun has EnemyManager")
	gs.add_xp(100)
	_assert(gs.player_level >= 2, "GameState levels up on XP")
	arena.queue_free()
	await process_frame
	gs.is_run_active = false
