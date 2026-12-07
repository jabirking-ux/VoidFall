extends Node
## Centralized data registry loading all JSON definitions under res://data/.

var characters: Dictionary = {}
var weapons: Dictionary = {}
var evolutions: Dictionary = {}
var passives: Dictionary = {}
var enemies: Dictionary = {}
var stages: Dictionary = {}
var meta_upgrades: Dictionary = {}
var achievements: Dictionary = {}
var palette: Dictionary = {}

var _loaded: bool = false


func _ready() -> void:
	load_all()


func load_all() -> void:
	if _loaded:
		return
	_loaded = true
	_load_characters()
	_load_weapons()
	_load_passives()
	_load_enemies()
	_load_stages()
	_load_progression()
	_load_palette()


func _read_json(path: String) -> Variant:
	if not FileAccess.file_exists(path):
		push_error("DataRegistry: Missing data file: %s" % path)
		return null
	var f := FileAccess.open(path, FileAccess.READ)
	if f == null:
		push_error("DataRegistry: Failed to open %s" % path)
		return null
	var text := f.get_as_text()
	f.close()
	var parsed: Variant = JSON.parse_string(text)
	if parsed == null:
		push_error("DataRegistry: Invalid JSON in %s" % path)
	return parsed


func _load_characters() -> void:
	var data: Variant = _read_json("res://data/characters/characters.json")
	if data is Dictionary and data.has("characters"):
		for c in data["characters"]:
			characters[c["id"]] = c


func _load_weapons() -> void:
	var data: Variant = _read_json("res://data/weapons/weapons.json")
	if data is Dictionary:
		for w in data.get("weapons", []):
			weapons[w["id"]] = w
		for e in data.get("evolutions", []):
			evolutions[e["id"]] = e


func _load_passives() -> void:
	var data: Variant = _read_json("res://data/upgrades/upgrades.json")
	if data is Dictionary:
		for p in data.get("passives", []):
			passives[p["id"]] = p


func _load_enemies() -> void:
	var data: Variant = _read_json("res://data/enemies/enemies.json")
	if data is Dictionary:
		for e in data.get("enemies", []):
			enemies[e["id"]] = e


func _load_stages() -> void:
	var data: Variant = _read_json("res://data/stages/stages.json")
	if data is Dictionary:
		for s in data.get("stages", []):
			stages[s["id"]] = s


func _load_progression() -> void:
	var data: Variant = _read_json("res://data/progression/progression.json")
	if data is Dictionary:
		for m in data.get("meta_upgrades", []):
			meta_upgrades[m["id"]] = m
		for a in data.get("achievements", []):
			achievements[a["id"]] = a


func _load_palette() -> void:
	var data: Variant = _read_json("res://assets/palettes/voidfall_palette.json")
	if data is Dictionary:
		palette = data.get("colors", {})


func get_color(key: String, fallback: Color = Color.WHITE) -> Color:
	if palette.has(key):
		return Color(palette[key])
	return fallback
