class_name ArenaManager
extends Node2D
## Orchestrates the 1600x1600 procedural arena, boundary walls, hazards,
## gameplay managers, and UI modal connections.

const ARENA_WIDTH := 1600.0
const ARENA_HEIGHT := 1600.0
const TILE_SIZE := 16
const TILES_X := 100
const TILES_Y := 100

@onready var sim_bridge: SimBridge = $SimBridge
@onready var environment_layer: Node2D = $EnvironmentLayer
@onready var pickup_manager: PickupManager = $PickupManager
@onready var enemy_manager: EnemyManager = $EnemyManager
@onready var weapon_manager: WeaponManager = $WeaponManager
@onready var player: PlayerController = $Player
@onready var ui_layer: CanvasLayer = $UILayer

var _hazards: Array[Dictionary] = []
var _hazard_tick_timer: float = 0.0

var _hud: Node = null
var _upgrade_modal: Node = null
var _pause_menu: Node = null
var _results_screen: Node = null
var _pending_endless_intro: bool = false
var _pending_bonus_levels: int = 0
var _endless_music_player: AudioStreamPlayer = null


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_PAUSABLE
	if not GameState.is_run_active:
		GameState.start_new_run(GameState.selected_character_id, GameState.selected_stage_id)

	sim_bridge.reset(ARENA_WIDTH, ARENA_HEIGHT, 48.0)

	_wire_systems()
	_build_arena()
	_setup_atmosphere()
	_setup_ui()

	player.global_position = Vector2(ARENA_WIDTH * 0.5, ARENA_HEIGHT * 0.5)
	player.initialize_character(GameState.selected_character_id)
	weapon_manager.initialize_starting_weapon(GameState.selected_character_id)

	GameState.level_up_triggered.connect(_on_level_up)
	GameState.run_ended.connect(_on_run_ended)

	if GameState.is_majin_stage():
		get_tree().set_auto_accept_quit(false)
		GameState.is_hacker_fight = false
		if player:
			player.base_max_hp = 600.0
			player.max_hp = 600.0
			player.current_hp = 600.0
			GameState.hp_changed.emit(600.0, 600.0)
		_pending_endless_intro = true
		_pending_bonus_levels = 2
		GameState.add_xp(GameState.next_xp_threshold)


func _notification(what: int) -> void:
	if what == NOTIFICATION_WM_CLOSE_REQUEST and GameState.is_majin_stage():
		# Fun is infinite: block closing the window during Endless Majin / Origin X stages.
		pass


func _process(_delta: float) -> void:
	if _pending_bonus_levels > 0 and not get_tree().paused:
		_pending_bonus_levels -= 1
		GameState.add_xp(GameState.next_xp_threshold)
	elif _pending_endless_intro and not get_tree().paused:
		_pending_endless_intro = false
		_start_endless_majin_intro()
	if _endless_music_player != null and is_instance_valid(_endless_music_player) and _endless_music_player.playing and _endless_music_player.stream != null:
		var len_sec := _endless_music_player.stream.get_length()
		if len_sec > 5.0 and _endless_music_player.get_playback_position() >= len_sec - 3.0:
			_endless_music_player.play(2.0)


func _add_endless_window_controls() -> void:
	var layer := CanvasLayer.new()
	layer.layer = 95
	layer.process_mode = Node.PROCESS_MODE_ALWAYS
	add_child(layer)

	var hbox := HBoxContainer.new()
	hbox.set_anchors_and_offsets_preset(Control.PRESET_TOP_RIGHT)
	hbox.offset_left = -76
	hbox.offset_right = -8
	hbox.offset_top = 8
	hbox.offset_bottom = 36
	hbox.add_theme_constant_override("separation", 4)
	layer.add_child(hbox)

	var min_btn := Button.new()
	min_btn.text = "_"
	min_btn.custom_minimum_size = Vector2(30, 26)
	min_btn.pressed.connect(func() -> void:
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_MINIMIZED)
	)
	hbox.add_child(min_btn)

	var fs_btn := Button.new()
	fs_btn.text = "□"
	fs_btn.custom_minimum_size = Vector2(30, 26)
	fs_btn.pressed.connect(_on_endless_fullscreen_pressed)
	hbox.add_child(fs_btn)


func _on_endless_fullscreen_pressed() -> void:
	var mode := DisplayServer.window_get_mode()
	if mode == DisplayServer.WINDOW_MODE_FULLSCREEN:
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_WINDOWED)
	else:
		DisplayServer.window_set_mode(DisplayServer.WINDOW_MODE_FULLSCREEN)


func _wire_systems() -> void:
	player.enemy_manager = enemy_manager
	player.weapon_manager = weapon_manager

	pickup_manager.player = player

	enemy_manager.sim_bridge = sim_bridge
	enemy_manager.player = player
	enemy_manager.pickup_manager = pickup_manager
	enemy_manager.weapon_manager = weapon_manager
	enemy_manager.enemy_damaged.connect(_on_enemy_damaged)

	weapon_manager.sim_bridge = sim_bridge
	weapon_manager.player = player
	weapon_manager.enemy_manager = enemy_manager


func _start_endless_majin_intro() -> void:
	if AudioManager and AudioManager.has_method("stop_music"):
		AudioManager.stop_music()
	var layer := CanvasLayer.new()
	layer.name = "EndlessIntroLayer"
	layer.layer = 90
	add_child(layer)

	var dim := ColorRect.new()
	dim.color = Color(0.02, 0.02, 0.06, 0.90)
	dim.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	dim.mouse_filter = Control.MOUSE_FILTER_STOP
	layer.add_child(dim)

	var tex := SimBridge.load_texture_or_fallback("res://assets/svg/ui/endless_act_card.svg", Vector2i(640, 280), Color(0.57, 0.53, 0.91))

	var card := TextureRect.new()
	card.texture = tex
	card.custom_minimum_size = Vector2(460, 200)
	card.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	card.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	card.set_anchors_and_offsets_preset(Control.PRESET_CENTER)
	card.offset_left = -230
	card.offset_right = 230
	card.offset_top = -100
	card.offset_bottom = 100
	layer.add_child(card)

	var ogg_path := "res://assets/audio/music/endless_majin.ogg"
	var music_path := "res://assets/audio/music/endless_majin.mp3"
	var stream: AudioStream = null
	if ResourceLoader.exists(ogg_path):
		stream = load(ogg_path) as AudioStream
	if stream == null and FileAccess.file_exists(ogg_path):
		stream = AudioStreamOggVorbis.load_from_file(ogg_path)
	if stream == null and ResourceLoader.exists(music_path):
		stream = load(music_path) as AudioStream
	if stream == null and FileAccess.file_exists(music_path):
		stream = AudioStreamMP3.load_from_file(music_path)
	if stream:
		if stream is AudioStreamMP3:
			(stream as AudioStreamMP3).loop = false
		elif stream is AudioStreamOggVorbis:
			(stream as AudioStreamOggVorbis).loop = false
		var mp := AudioStreamPlayer.new()
		mp.name = "EndlessMusicPlayer"
		mp.process_mode = Node.PROCESS_MODE_PAUSABLE
		mp.stream = stream
		mp.pitch_scale = 0.95
		var settings: Dictionary = SaveManager.data.get("settings", {})
		var master_vol := float(settings.get("master_volume", 0.85))
		var music_vol := float(settings.get("music_volume", 0.65))
		mp.volume_db = linear_to_db(maxf(0.0001, master_vol * music_vol * 0.95))
		mp.finished.connect(func() -> void:
			if is_instance_valid(mp):
				mp.play(2.0)
		)
		add_child(mp)
		mp.play()
		_endless_music_player = mp

	if enemy_manager and enemy_manager.has_method("spawn_boss"):
		var stage_cfg: Dictionary = DataRegistry.stages.get(GameState.selected_stage_id, {})
		var boss_id := str(stage_cfg.get("boss_id", "origin_x_majin" if GameState.selected_stage_id == "origin_x" else "majin_sonic"))
		enemy_manager.spawn_boss(boss_id, 1.0)

	var tw := create_tween()
	tw.tween_interval(0.95)
	tw.tween_property(card, "position:x", 1400.0, 0.55).set_ease(Tween.EASE_IN).set_trans(Tween.TRANS_CUBIC)
	tw.parallel().tween_property(dim, "color:a", 0.0, 0.45)
	tw.tween_callback(layer.queue_free)


func _build_arena() -> void:
	var stage_id := GameState.selected_stage_id
	var stage_cfg: Dictionary = DataRegistry.stages.get(stage_id, {})
	if stage_cfg.is_empty() and not DataRegistry.stages.is_empty():
		stage_id = DataRegistry.stages.keys()[0]
		stage_cfg = DataRegistry.stages[stage_id]

	var seed_val := int(Time.get_unix_time_from_system()) ^ stage_id.hash()
	var arena_data := sim_bridge.generate_arena(seed_val, stage_id, TILES_X, TILES_Y)

	var ground_col := Color(0.122, 0.220, 0.153)
	var obs_col := Color(0.184, 0.420, 0.278)
	var haz_col := Color(0.616, 0.306, 0.867)
	if stage_id == "ancient_ruins":
		ground_col = Color(0.208, 0.192, 0.278)
		obs_col = Color(0.333, 0.314, 0.439)
	elif stage_id == "volcanic_wasteland":
		ground_col = Color(0.220, 0.129, 0.149)
		obs_col = Color(0.341, 0.208, 0.235)
		haz_col = Color(1.0, 0.482, 0.0)

	var ground_tex := SimBridge.load_texture_or_fallback(str(stage_cfg.get("ground_tile", "")), Vector2i(16, 16), ground_col)
	var obs_tex := SimBridge.load_texture_or_fallback(str(stage_cfg.get("obstacle_sprite", "")), Vector2i(32, 32), obs_col)
	var haz_tex := SimBridge.load_texture_or_fallback(str(stage_cfg.get("hazard_sprite", "")), Vector2i(16, 16), haz_col)

	# Tiled ground across 1600x1600 using texture repeat
	var ground := Sprite2D.new()
	ground.texture = ground_tex
	ground.centered = false
	ground.texture_repeat = CanvasItem.TEXTURE_REPEAT_ENABLED
	ground.region_enabled = true
	ground.region_rect = Rect2(0.0, 0.0, ARENA_WIDTH, ARENA_HEIGHT)
	ground.z_index = -11
	environment_layer.add_child(ground)

	# Subtle ground tile variation (random 90-deg rotation & flip) to break up grid repetition
	var tile_rng := RandomNumberGenerator.new()
	tile_rng.seed = seed_val ^ 0x5F3759DF
	for _i in range(60):
		var tx := tile_rng.randi_range(0, TILES_X - 1) * TILE_SIZE + TILE_SIZE * 0.5
		var ty := tile_rng.randi_range(0, TILES_Y - 1) * TILE_SIZE + TILE_SIZE * 0.5
		var tile_sp := Sprite2D.new()
		tile_sp.texture = ground_tex
		tile_sp.position = Vector2(tx, ty)
		tile_sp.rotation = float(tile_rng.randi() % 4) * (PI * 0.5)
		tile_sp.flip_h = tile_rng.randi() % 2 == 0
		tile_sp.flip_v = tile_rng.randi() % 2 == 0
		var shade := tile_rng.randf_range(0.88, 1.12)
		tile_sp.modulate = Color(shade, shade, shade, tile_rng.randf_range(0.45, 0.75))
		tile_sp.z_index = -10
		environment_layer.add_child(tile_sp)

	# Decorations
	for dec in arena_data.get("decorations", []):
		var sp := Sprite2D.new()
		sp.texture = ground_tex
		sp.position = Vector2(float(dec.get("x", 0.0)), float(dec.get("y", 0.0)))
		sp.modulate = Color(1.15, 1.15, 1.15, 0.45)
		sp.z_index = -9
		environment_layer.add_child(sp)

	# Hazards (16x16 damaging zones)
	_hazards.clear()
	for haz in arena_data.get("hazards", []):
		var hpos := Vector2(float(haz.get("x", 0.0)), float(haz.get("y", 0.0)))
		var sp := Sprite2D.new()
		sp.texture = haz_tex
		sp.position = hpos
		sp.z_index = -5
		environment_layer.add_child(sp)
		_hazards.append({
			"pos": hpos,
			"radius": float(haz.get("radius", 10.0)),
			"dps": float(haz.get("dps", 6.0))
		})

	# Obstacles (32x32 with collision on layer 1)
	for obs in arena_data.get("obstacles", []):
		var opos := Vector2(float(obs.get("x", 0.0)), float(obs.get("y", 0.0)))
		var body := StaticBody2D.new()
		body.collision_layer = 1
		body.collision_mask = 0
		body.position = opos

		var sp := Sprite2D.new()
		sp.texture = obs_tex
		body.add_child(sp)

		var col := CollisionShape2D.new()
		var shape := CircleShape2D.new()
		shape.radius = float(obs.get("radius", 14.0))
		col.shape = shape
		body.add_child(col)

		environment_layer.add_child(body)

	_build_boundary_walls()


func _setup_atmosphere() -> void:
	if DisplayServer.get_name() == "headless":
		return

	# 1. Subtle radial vignette (CanvasLayer + ColorRect with radial gradient shader)
	var vig_layer := CanvasLayer.new()
	vig_layer.name = "VignetteLayer"
	vig_layer.layer = maxi(0, ui_layer.layer - 1)
	add_child(vig_layer)

	var vig_rect := ColorRect.new()
	vig_rect.name = "VignetteRect"
	vig_rect.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	vig_rect.mouse_filter = Control.MOUSE_FILTER_IGNORE

	var shader := Shader.new()
	shader.code = """shader_type canvas_item;
uniform float intensity : hint_range(0.0, 1.0) = 0.42;
uniform float softness : hint_range(0.05, 1.0) = 0.55;

void fragment() {
	vec2 uv = UV - vec2(0.5);
	float dist = length(uv) * 1.41421356;
	float vig = smoothstep(0.45, 0.45 + softness, dist);
	COLOR = vec4(0.02, 0.01, 0.04, vig * intensity);
}
"""
	var mat := ShaderMaterial.new()
	mat.shader = shader
	vig_rect.material = mat
	vig_layer.add_child(vig_rect)

	# 2. Ambient drifting particles attached to the player/camera
	var particles := CPUParticles2D.new()
	particles.name = "AmbientParticles"
	particles.amount = 28
	particles.lifetime = 3.5
	particles.preprocess = 2.0
	particles.emission_shape = CPUParticles2D.EMISSION_SHAPE_RECTANGLE
	particles.emission_rect_extents = Vector2(260.0, 160.0)
	particles.scale_amount_min = 1.0
	particles.scale_amount_max = 2.2
	particles.z_index = 5

	var stage_id := GameState.selected_stage_id
	if stage_id == "ancient_ruins":
		particles.color = Color(0.55, 0.72, 1.0, 0.5)
		particles.gravity = Vector2(0.0, -4.0)
		particles.direction = Vector2(0.0, -1.0)
		particles.spread = 180.0
		particles.initial_velocity_min = 3.0
		particles.initial_velocity_max = 10.0
	elif stage_id == "volcanic_wasteland":
		particles.color = Color(1.0, 0.45, 0.12, 0.7)
		particles.gravity = Vector2(6.0, -28.0)
		particles.direction = Vector2(0.15, -1.0)
		particles.spread = 35.0
		particles.initial_velocity_min = 10.0
		particles.initial_velocity_max = 24.0
	else:
		# Forgotten Forest: glowing emerald/violet spores
		particles.color = Color(0.35, 0.95, 0.55, 0.55)
		particles.gravity = Vector2(4.0, -8.0)
		particles.direction = Vector2(0.0, -1.0)
		particles.spread = 180.0
		particles.initial_velocity_min = 4.0
		particles.initial_velocity_max = 12.0

	player.add_child(particles)


func _build_boundary_walls() -> void:
	var wall_defs := [
		[Vector2(ARENA_WIDTH * 0.5, -16.0), Vector2(ARENA_WIDTH + 64.0, 32.0)],
		[Vector2(ARENA_WIDTH * 0.5, ARENA_HEIGHT + 16.0), Vector2(ARENA_WIDTH + 64.0, 32.0)],
		[Vector2(-16.0, ARENA_HEIGHT * 0.5), Vector2(32.0, ARENA_HEIGHT + 64.0)],
		[Vector2(ARENA_WIDTH + 16.0, ARENA_HEIGHT * 0.5), Vector2(32.0, ARENA_HEIGHT + 64.0)]
	]
	for wd in wall_defs:
		var wall := StaticBody2D.new()
		wall.collision_layer = 1
		wall.collision_mask = 0
		wall.position = wd[0]
		var col := CollisionShape2D.new()
		var rect := RectangleShape2D.new()
		rect.size = wd[1]
		col.shape = rect
		wall.add_child(col)
		environment_layer.add_child(wall)


func _setup_ui() -> void:
	if ResourceLoader.exists("res://scenes/ui/hud.tscn"):
		_hud = (ResourceLoader.load("res://scenes/ui/hud.tscn") as PackedScene).instantiate()
		ui_layer.add_child(_hud)
		if _hud.has_method("bind_player"):
			_hud.bind_player(player, weapon_manager)

	if ResourceLoader.exists("res://scenes/ui/upgrade_modal.tscn"):
		_upgrade_modal = (ResourceLoader.load("res://scenes/ui/upgrade_modal.tscn") as PackedScene).instantiate()
		_upgrade_modal.process_mode = Node.PROCESS_MODE_WHEN_PAUSED
		_upgrade_modal.visible = false
		ui_layer.add_child(_upgrade_modal)
		if _upgrade_modal.has_signal("upgrade_selected"):
			_upgrade_modal.connect("upgrade_selected", _on_upgrade_selected)

	if ResourceLoader.exists("res://scenes/ui/pause_menu.tscn"):
		_pause_menu = (ResourceLoader.load("res://scenes/ui/pause_menu.tscn") as PackedScene).instantiate()
		_pause_menu.process_mode = Node.PROCESS_MODE_WHEN_PAUSED
		_pause_menu.visible = false
		ui_layer.add_child(_pause_menu)

	if ResourceLoader.exists("res://scenes/ui/results_screen.tscn"):
		_results_screen = (ResourceLoader.load("res://scenes/ui/results_screen.tscn") as PackedScene).instantiate()
		_results_screen.process_mode = Node.PROCESS_MODE_ALWAYS
		_results_screen.visible = false
		ui_layer.add_child(_results_screen)


func _physics_process(delta: float) -> void:
	if not GameState.is_run_active:
		return

	GameState.run_elapsed += delta
	_step_hazards(delta)


func _step_hazards(delta: float) -> void:
	_hazard_tick_timer -= delta
	if _hazard_tick_timer > 0.0:
		return
	_hazard_tick_timer = 0.5
	var ppos := player.global_position
	for h in _hazards:
		if ppos.distance_to(h["pos"] as Vector2) <= float(h["radius"]) + 4.0:
			player.take_damage(float(h["dps"]) * 0.5)
			break


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("pause_game") and GameState.is_run_active:
		if _upgrade_modal and _upgrade_modal.visible:
			return
		_toggle_pause()


func _toggle_pause() -> void:
	var paused := not get_tree().paused
	get_tree().paused = paused
	if _pause_menu:
		_pause_menu.visible = paused
		if paused and _pause_menu.has_method("open_menu"):
			_pause_menu.open_menu()


func _on_enemy_damaged(pos: Vector2, amount: float, is_crit: bool) -> void:
	weapon_manager.spawn_damage_number(pos, amount, is_crit)


func _on_level_up(_new_level: int) -> void:
	AudioManager.play_sfx("level_up")
	var choices := weapon_manager.get_upgrade_choices(3)
	if _upgrade_modal and _upgrade_modal.has_method("show_options"):
		get_tree().paused = true
		_upgrade_modal.show_options(choices)
	elif _upgrade_modal and _upgrade_modal.has_method("show_choices"):
		get_tree().paused = true
		_upgrade_modal.show_choices(choices)
	elif not choices.is_empty():
		weapon_manager.apply_upgrade_choice(choices[0])


func _on_upgrade_selected(choice: Dictionary) -> void:
	weapon_manager.apply_upgrade_choice(choice)
	if _upgrade_modal:
		_upgrade_modal.visible = false
	get_tree().paused = false


func _on_run_ended(victory: bool, summary: Dictionary) -> void:
	if victory and GameState.is_majin_stage() and get_tree() != null:
		get_tree().set_auto_accept_quit(true)
	if _endless_music_player != null and is_instance_valid(_endless_music_player):
		_endless_music_player.stop()
		_endless_music_player.queue_free()
	_endless_music_player = null
	if _results_screen:
		if _results_screen.has_method("show_results"):
			_results_screen.show_results(victory, summary)
		_results_screen.visible = true
