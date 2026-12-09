extends Control
## Progression, Meta-Upgrades, Stats & Achievements Menu for VOIDFALL (480x270).

@onready var _back_btn: Button = %BackButton
@onready var _shards_label: Label = %ShardsLabel
@onready var _tabs: TabContainer = %Tabs
@onready var _meta_list: VBoxContainer = %MetaUpgradesList
@onready var _stats_list: VBoxContainer = %StatsList
@onready var _ach_list: VBoxContainer = %AchievementsList


func _ready() -> void:
	theme = UITheme.get_theme()
	UITheme.animate_corner_reveal(self)
	_shards_label.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
	_back_btn.pressed.connect(_on_back_pressed)
	_bind_focus_scale(_back_btn)
	SaveManager.save_updated.connect(_refresh_all)

	_refresh_all()
	_back_btn.grab_focus()


func _bind_focus_scale(btn: Button) -> void:
	if DisplayServer.get_name() == "headless":
		return
	btn.focus_entered.connect(func() -> void:
		btn.pivot_offset = btn.size * 0.5
		var tw := create_tween().set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
		tw.tween_property(btn, "scale", Vector2(1.04, 1.04), 0.12)
	)
	btn.focus_exited.connect(func() -> void:
		btn.pivot_offset = btn.size * 0.5
		var tw := create_tween().set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
		tw.tween_property(btn, "scale", Vector2.ONE, 0.1)
	)


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("ui_cancel"):
		get_viewport().set_input_as_handled()
		_on_back_pressed()


func _refresh_all() -> void:
	_shards_label.text = "%d SHARDS" % SaveManager.get_shards()
	_build_meta_upgrades()
	_build_stats()
	_build_achievements()


func _build_meta_upgrades() -> void:
	for child in _meta_list.get_children():
		child.queue_free()

	for uid in DataRegistry.meta_upgrades.keys():
		var cfg: Dictionary = DataRegistry.meta_upgrades[uid]
		var rank := SaveManager.get_meta_rank(uid)
		var max_rank := int(cfg.get("max_rank", 5))
		var cost := SaveManager.get_meta_cost(uid)
		var is_max := rank >= max_rank

		var row_panel := PanelContainer.new()
		row_panel.add_theme_stylebox_override(
			"panel",
			UITheme.make_panel_style(UITheme.color("ui_bg_dark", Color("#0f0c1a")), UITheme.color("ui_border", Color("#4a3b75")), 1, 6, 4)
		)
		var hbox := HBoxContainer.new()
		hbox.add_theme_constant_override("separation", 6)
		row_panel.add_child(hbox)

		var info_vbox := VBoxContainer.new()
		info_vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		info_vbox.add_theme_constant_override("separation", 1)
		hbox.add_child(info_vbox)

		var name_lbl := Label.new()
		name_lbl.text = "%s  (Rank %d / %d)" % [cfg.get("name", uid), rank, max_rank]
		info_vbox.add_child(name_lbl)

		var desc_lbl := Label.new()
		desc_lbl.text = cfg.get("description", "")
		desc_lbl.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
		desc_lbl.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
		info_vbox.add_child(desc_lbl)

		var buy_btn := Button.new()
		buy_btn.custom_minimum_size = Vector2(92, 20)
		if is_max:
			buy_btn.text = "MAXED"
			buy_btn.disabled = true
		else:
			buy_btn.text = "Upgrade (%d)" % cost
			buy_btn.disabled = SaveManager.get_shards() < cost
			buy_btn.pressed.connect(_on_buy_meta.bind(uid))
		_bind_focus_scale(buy_btn)
		hbox.add_child(buy_btn)

		_meta_list.add_child(row_panel)


func _build_stats() -> void:
	for child in _stats_list.get_children():
		child.queue_free()

	var stats: Dictionary = SaveManager.data.get("stats", {})
	var rows := [
		["Total Runs", str(int(stats.get("total_runs", 0)))],
		["Victories", str(int(stats.get("victories", 0)))],
		["Total Enemies Slain", str(int(stats.get("total_kills", 0)))],
		["Total Time Survived", UITheme.format_time(float(stats.get("total_time_sec", 0.0)))],
		["Best Survival Time", UITheme.format_time(float(stats.get("best_time_sec", 0.0)))],
		["Highest Level Reached", str(int(stats.get("highest_level", 1)))]
	]

	for r in rows:
		var hbox := HBoxContainer.new()
		var k_lbl := Label.new()
		k_lbl.text = r[0]
		k_lbl.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		k_lbl.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
		var v_lbl := Label.new()
		v_lbl.text = r[1]
		v_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		hbox.add_child(k_lbl)
		hbox.add_child(v_lbl)
		_stats_list.add_child(hbox)


func _build_achievements() -> void:
	for child in _ach_list.get_children():
		child.queue_free()

	var unlocked_list: Array = SaveManager.data.get("achievements", [])
	for aid in DataRegistry.achievements.keys():
		var cfg: Dictionary = DataRegistry.achievements[aid]
		var unlocked: bool = aid in unlocked_list
		var border_col := UITheme.color("gold_bright", Color("#f4c430")) if unlocked else UITheme.color("ui_border", Color("#4a3b75"))

		var panel := PanelContainer.new()
		panel.add_theme_stylebox_override(
			"panel",
			UITheme.make_panel_style(UITheme.color("ui_bg_dark", Color("#0f0c1a")), border_col, 1, 6, 4)
		)
		var hbox := HBoxContainer.new()
		hbox.add_theme_constant_override("separation", 6)
		panel.add_child(hbox)

		var vbox := VBoxContainer.new()
		vbox.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		vbox.add_theme_constant_override("separation", 1)
		hbox.add_child(vbox)

		var name_lbl := Label.new()
		name_lbl.text = cfg.get("name", aid)
		if unlocked:
			name_lbl.add_theme_color_override("font_color", UITheme.color("gold_bright", Color("#f4c430")))
		vbox.add_child(name_lbl)

		var desc_lbl := Label.new()
		desc_lbl.text = cfg.get("description", "")
		desc_lbl.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
		desc_lbl.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
		vbox.add_child(desc_lbl)

		var status_lbl := Label.new()
		status_lbl.horizontal_alignment = HORIZONTAL_ALIGNMENT_RIGHT
		status_lbl.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
		status_lbl.add_theme_font_size_override("font_size", UITheme.FONT_SIZE_SM)
		if unlocked:
			status_lbl.text = "UNLOCKED"
			status_lbl.add_theme_color_override("font_color", UITheme.color("toxic_bright", Color("#64df6b")))
		else:
			status_lbl.text = "+%d Shards" % int(cfg.get("reward_shards", 0))
			status_lbl.add_theme_color_override("font_color", UITheme.color("ui_text_muted", Color("#a398bf")))
		hbox.add_child(status_lbl)

		_ach_list.add_child(panel)


func _on_buy_meta(uid: String) -> void:
	if SaveManager.purchase_meta_upgrade(uid):
		UITheme.play_click()
		_refresh_all()


func _on_back_pressed() -> void:
	UITheme.play_click()
	SceneRouter.go_to("res://scenes/main/main_menu.tscn")
