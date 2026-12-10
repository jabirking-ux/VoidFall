extends Node
## Versioned, corruption-resilient save and meta-progression manager.

const SAVE_PATH := "user://voidfall_save.json"
const SAVE_KEY := "VOIDFALL_42_ENCRYPTED_SAVE_KEY"
const BACKUP_PATH := "user://voidfall_save.bak.json"
const SAVE_VERSION := 1

signal save_updated()

var data: Dictionary = {}


func _ready() -> void:
	load_save()


func default_save() -> Dictionary:
	return {
		"version": SAVE_VERSION,
		"void_shards": 0,
		"unlocked_characters": ["vael", "lyra"],
		"unlocked_stages": ["forgotten_forest"],
		"meta_ranks": {},
		"achievements": [],
		"stats": {
			"total_runs": 0,
			"victories": 0,
			"total_kills": 0,
			"total_time_sec": 0.0,
			"best_time_sec": 0.0,
			"highest_level": 1
		},
		"settings": {
			"master_volume": 0.85,
			"music_volume": 0.65,
			"sfx_volume": 0.85,
			"fullscreen": false,
			"screen_shake": true,
			"damage_numbers": true
		}
	}


func load_save() -> void:
	var loaded := _try_read_save(SAVE_PATH)
	if loaded.is_empty():
		loaded = _try_read_save(BACKUP_PATH)
		if not loaded.is_empty():
			push_warning("SaveManager: Recovered save from backup.")
	if loaded.is_empty():
		data = default_save()
		write_save()
	else:
		data = _migrate_and_validate(loaded)


func _try_read_save(path: String) -> Dictionary:
	if not FileAccess.file_exists(path):
		return {}
	var f := FileAccess.open_encrypted_with_pass(path, FileAccess.READ, SAVE_KEY)
	if f == null:
		f = FileAccess.open(path, FileAccess.READ)
	if f == null:
		return {}
	var txt := f.get_as_text()
	f.close()
	var parsed: Variant = JSON.parse_string(txt)
	if parsed is Dictionary:
		return parsed
	push_warning("SaveManager: Corrupted save at %s" % path)
	return {}


func _migrate_and_validate(raw: Dictionary) -> Dictionary:
	var def := default_save()
	for k in def.keys():
		if not raw.has(k):
			raw[k] = def[k]
	if raw["stats"] is Dictionary:
		for sk in def["stats"].keys():
			if not raw["stats"].has(sk):
				raw["stats"][sk] = def["stats"][sk]
	else:
		raw["stats"] = def["stats"]
	if raw["settings"] is Dictionary:
		for sk in def["settings"].keys():
			if not raw["settings"].has(sk):
				raw["settings"][sk] = def["settings"][sk]
	else:
		raw["settings"] = def["settings"]
	for sid in ["frozen_ruins", "corrupted_temple"]:
		if raw.has("unlocked_stages") and raw["unlocked_stages"] is Array and not (sid in raw["unlocked_stages"]):
			raw["unlocked_stages"].append(sid)
	raw["version"] = SAVE_VERSION
	return raw


func write_save() -> void:
	# Write backup of existing valid save before overwriting
	if FileAccess.file_exists(SAVE_PATH):
		var old_f := FileAccess.open(SAVE_PATH, FileAccess.READ)
		if old_f != null:
			var old_txt := old_f.get_as_text()
			old_f.close()
			if JSON.parse_string(old_txt) is Dictionary:
				var bak := FileAccess.open(BACKUP_PATH, FileAccess.WRITE)
				if bak != null:
					bak.store_string(old_txt)
					bak.close()

	var f := FileAccess.open_encrypted_with_pass(SAVE_PATH, FileAccess.WRITE, SAVE_KEY)
	if f == null:
		push_error("SaveManager: Could not write save file.")
		return
	f.store_string(JSON.stringify(data, "\t"))
	f.close()
	save_updated.emit()


func get_shards() -> int:
	return int(data.get("void_shards", 0))


func is_character_unlocked(char_id: String) -> bool:
	return char_id in data.get("unlocked_characters", [])


func unlock_character(char_id: String, cost: int) -> bool:
	if is_character_unlocked(char_id):
		return true
	if get_shards() < cost:
		return false
	data["void_shards"] = get_shards() - cost
	var arr: Array = data["unlocked_characters"]
	arr.append(char_id)
	write_save()
	return true


func is_stage_unlocked(stage_id: String) -> bool:
	return stage_id in data.get("unlocked_stages", [])


func get_meta_rank(upgrade_id: String) -> int:
	return int(data.get("meta_ranks", {}).get(upgrade_id, 0))


func get_meta_cost(upgrade_id: String) -> int:
	var cfg: Dictionary = DataRegistry.meta_upgrades.get(upgrade_id, {})
	if cfg.is_empty():
		return 999999
	var rank := get_meta_rank(upgrade_id)
	return int(cfg.get("base_cost", 40)) + rank * int(cfg.get("cost_step", 30))


func purchase_meta_upgrade(upgrade_id: String) -> bool:
	var cfg: Dictionary = DataRegistry.meta_upgrades.get(upgrade_id, {})
	if cfg.is_empty():
		return false
	var rank := get_meta_rank(upgrade_id)
	if rank >= int(cfg.get("max_rank", 5)):
		return false
	var cost := get_meta_cost(upgrade_id)
	if get_shards() < cost:
		return false
	data["void_shards"] = get_shards() - cost
	data["meta_ranks"][upgrade_id] = rank + 1
	write_save()
	return true


func get_meta_bonus(stat_name: String) -> float:
	var total := 0.0
	var ranks: Dictionary = data.get("meta_ranks", {})
	for uid in ranks.keys():
		var cfg: Dictionary = DataRegistry.meta_upgrades.get(uid, {})
		if cfg.get("stat", "") == stat_name:
			total += float(ranks[uid]) * float(cfg.get("per_rank", 0.0))
	return total


func unlock_achievement(ach_id: String) -> void:
	var unlocked: Array = data.get("achievements", [])
	if ach_id in unlocked:
		return
	unlocked.append(ach_id)
	var cfg: Dictionary = DataRegistry.achievements.get(ach_id, {})
	data["void_shards"] = get_shards() + int(cfg.get("reward_shards", 0))
	write_save()


func record_run(summary: Dictionary) -> void:
	var shards_earned := int(summary.get("shards_earned", 0))
	data["void_shards"] = get_shards() + shards_earned
	var stats: Dictionary = data["stats"]
	stats["total_runs"] = int(stats.get("total_runs", 0)) + 1
	if summary.get("victory", false):
		stats["victories"] = int(stats.get("victories", 0)) + 1
		var order := ["forgotten_forest", "ancient_ruins", "volcanic_wasteland", "frozen_ruins", "corrupted_temple"]
		var cleared_stage := str(summary.get("stage_id", "forgotten_forest"))
		var idx := order.find(cleared_stage)
		if idx != -1 and idx + 1 < order.size():
			var next_stage: String = order[idx + 1]
			if not is_stage_unlocked(next_stage):
				data["unlocked_stages"].append(next_stage)
	var kills := int(summary.get("kills", 0))
	stats["total_kills"] = int(stats.get("total_kills", 0)) + kills
	var elapsed := float(summary.get("elapsed", 0.0))
	stats["total_time_sec"] = float(stats.get("total_time_sec", 0.0)) + elapsed
	stats["best_time_sec"] = maxf(float(stats.get("best_time_sec", 0.0)), elapsed)
	stats["highest_level"] = maxi(int(stats.get("highest_level", 1)), int(summary.get("level", 1)))

	if kills >= 100:
		unlock_achievement("first_blood")
	if int(stats["total_kills"]) >= 1000:
		unlock_achievement("slayer_1000")
	if summary.get("victory", false):
		unlock_achievement("archon_slain")

	write_save()
