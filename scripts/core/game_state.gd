extends Node
## Global run state and signals for VOIDFALL.

signal run_started(character_id: String, stage_id: String)
signal run_ended(victory: bool, summary: Dictionary)
signal hp_changed(current: float, max_hp: float)
signal xp_changed(xp: int, next_threshold: int, level: int)
signal level_up_triggered(new_level: int)
signal boss_spawned(boss_name: String, max_hp: float)
signal boss_hp_changed(current: float, max_hp: float)
signal boss_defeated(boss_name: String)
signal ability_cooldown_changed(remaining: float, total: float)
signal inventory_changed()

var selected_character_id: String = "vael"
var selected_stage_id: String = "forgotten_forest"

var is_run_active: bool = false
var simulation_no_autospawn: bool = false
var secret_boss_id: String = ""
var is_hacker_fight: bool = false
var controls_reversed: bool = false
var dev_unlocked: bool = false
var run_elapsed: float = 0.0
var run_kills: int = 0
var run_shards_earned: int = 0
var run_damage_dealt: float = 0.0
var player_level: int = 1
var player_xp: int = 0
var next_xp_threshold: int = 10

var last_run_summary: Dictionary = {}


func is_majin_stage(stage_id: String = "") -> bool:
	var sid := stage_id if stage_id != "" else selected_stage_id
	return sid in ["endless_majin", "origin_x"]


func start_new_run(character_id: String = "", stage_id: String = "") -> void:
	if character_id != "":
		selected_character_id = character_id
	if stage_id != "":
		selected_stage_id = stage_id
	is_run_active = true
	controls_reversed = false
	run_elapsed = 0.0
	run_kills = 0
	run_shards_earned = 0
	run_damage_dealt = 0.0
	player_level = 1
	player_xp = 0
	next_xp_threshold = xp_for_level(1)
	get_tree().paused = false
	run_started.emit(selected_character_id, selected_stage_id)


func xp_for_level(lvl: int) -> int:
	return 8 + lvl * 7 + int(pow(float(lvl), 1.45) * 2.0)


func add_xp(amount: int) -> void:
	if not is_run_active:
		return
	var boosted := maxi(1, ceili(float(amount) * 1.05))
	player_xp += boosted
	while player_xp >= next_xp_threshold:
		player_xp -= next_xp_threshold
		player_level += 1
		next_xp_threshold = xp_for_level(player_level)
		xp_changed.emit(player_xp, next_xp_threshold, player_level)
		level_up_triggered.emit(player_level)
	xp_changed.emit(player_xp, next_xp_threshold, player_level)


func finish_run(victory: bool, extra: Dictionary = {}) -> void:
	if not is_run_active:
		return
	is_run_active = false
	get_tree().paused = false
	var shard_mult: float = 1.0 + SaveManager.get_meta_bonus("shard_gain")
	var base_shards: int = run_shards_earned + int(run_kills / 8) + int(run_elapsed / 15.0)
	if victory:
		base_shards += 100
	var total_shards: int = int(round(float(base_shards) * shard_mult))
	last_run_summary = {
		"victory": victory,
		"character_id": selected_character_id,
		"stage_id": selected_stage_id,
		"elapsed": run_elapsed,
		"kills": run_kills,
		"level": player_level,
		"damage_dealt": run_damage_dealt,
		"shards_earned": total_shards,
		"weapons": extra.get("weapons", []),
		"passives": extra.get("passives", [])
	}
	SaveManager.record_run(last_run_summary)
	run_ended.emit(victory, last_run_summary)


var _hitstop_until_ms: int = 0


func trigger_hitstop(duration_sec: float = 0.025) -> void:
	if DisplayServer.get_name() == "headless":
		return
	var now_ms := Time.get_ticks_msec()
	if now_ms < _hitstop_until_ms:
		return
	_hitstop_until_ms = now_ms + int(duration_sec * 1000.0) + 120
	Engine.time_scale = 0.08
	var t := get_tree().create_timer(duration_sec, true, false, true)
	t.timeout.connect(func() -> void: Engine.time_scale = 1.0)
