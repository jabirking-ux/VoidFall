class_name UITheme
extends RefCounted
## Programmatic dark-arcane pixel-art Theme builder for VOIDFALL (480x270).

const FONT_SIZE_SM := 7
const FONT_SIZE_MD := 9
const FONT_SIZE_LG := 13
const FONT_SIZE_TITLE := 20

static var _cached_theme: Theme = null


static func color(key: String, fallback: Color = Color.WHITE) -> Color:
	if Engine.is_editor_hint():
		return fallback
	var dr := _get_data_registry()
	if dr != null and dr.has_method("get_color"):
		return dr.get_color(key, fallback)
	return fallback


static func _get_data_registry() -> Node:
	var loop := Engine.get_main_loop()
	if loop is SceneTree and loop.root.has_node("DataRegistry"):
		return loop.root.get_node("DataRegistry")
	return null


static func get_theme() -> Theme:
	if _cached_theme != null:
		return _cached_theme
	_cached_theme = build_theme()
	return _cached_theme


static func build_theme() -> Theme:
	var t := Theme.new()
	var px_font: Font = null
	if ResourceLoader.exists("res://assets/fonts/Silkscreen-Regular.ttf"):
		var ff := load("res://assets/fonts/Silkscreen-Regular.ttf") as FontFile
		if ff != null:
			ff.antialiasing = TextServer.FONT_ANTIALIASING_NONE
			ff.subpixel_positioning = TextServer.SUBPIXEL_POSITIONING_DISABLED
			px_font = ff
	if px_font == null:
		var sys := SystemFont.new()
		sys.font_names = PackedStringArray(["Cascadia Mono", "Consolas", "Courier New", "monospace"])
		sys.antialiasing = TextServer.FONT_ANTIALIASING_NONE
		sys.subpixel_positioning = TextServer.SUBPIXEL_POSITIONING_DISABLED
		px_font = sys
	t.default_font = px_font
	t.default_font_size = FONT_SIZE_MD

	var bg_dark := color("ui_bg_dark", Color("#0f0c1a"))
	var bg_panel := color("ui_bg_panel", Color("#1a152b"))
	var border := color("ui_border", Color("#4a3b75"))
	var border_hi := color("ui_border_highlight", Color("#9d4edd"))
	var text_pri := color("ui_text_primary", Color("#f1ecf8"))
	var text_mut := color("ui_text_muted", Color("#a398bf"))
	var gold := color("gold_bright", Color("#f4c430"))
	var void_dark := color("void_dark", Color("#2c164d"))
	var void_mid := color("void_mid", Color("#5c2799"))

	# Labels
	t.set_color("font_color", "Label", text_pri)
	t.set_color("font_shadow_color", "Label", Color(0.04, 0.03, 0.08, 0.85))
	t.set_constant("shadow_offset_x", "Label", 1)
	t.set_constant("shadow_offset_y", "Label", 1)
	t.set_font_size("font_size", "Label", FONT_SIZE_MD)

	# Panel & PanelContainer
	var panel_sb := make_panel_style(bg_panel, border, 1, 6, 5)
	t.set_stylebox("panel", "PanelContainer", panel_sb)
	t.set_stylebox("panel", "Panel", make_panel_style(bg_panel, border, 1, 0, 0))

	# Buttons (distinct rounded-corner arcane pill/bevel style)
	var btn_normal := make_panel_style(bg_panel, border, 1, 8, 4, 4)
	var btn_hover := make_panel_style(void_dark, border_hi, 1, 8, 4, 4)
	var btn_focus := make_panel_style(void_dark, gold, 1, 8, 4, 4)
	var btn_pressed := make_panel_style(void_mid, text_pri, 1, 8, 4, 4)
	var btn_disabled := make_panel_style(bg_dark, Color("#261d3d"), 1, 8, 4, 4)

	t.set_stylebox("normal", "Button", btn_normal)
	t.set_stylebox("hover", "Button", btn_hover)
	t.set_stylebox("focus", "Button", btn_focus)
	t.set_stylebox("pressed", "Button", btn_pressed)
	t.set_stylebox("disabled", "Button", btn_disabled)
	t.set_color("font_color", "Button", text_pri)
	t.set_color("font_hover_color", "Button", text_pri)
	t.set_color("font_focus_color", "Button", gold)
	t.set_color("font_pressed_color", "Button", text_pri)
	t.set_color("font_disabled_color", "Button", text_mut)
	t.set_font_size("font_size", "Button", FONT_SIZE_MD)

	# CheckBox
	t.set_stylebox("normal", "CheckBox", make_panel_style(Color(0, 0, 0, 0), Color(0, 0, 0, 0), 0, 2, 2))
	t.set_stylebox("hover", "CheckBox", make_panel_style(void_dark, border_hi, 1, 2, 2))
	t.set_stylebox("focus", "CheckBox", make_panel_style(void_dark, gold, 1, 2, 2))
	t.set_stylebox("pressed", "CheckBox", make_panel_style(void_dark, border_hi, 1, 2, 2))
	t.set_color("font_color", "CheckBox", text_pri)
	t.set_color("font_focus_color", "CheckBox", gold)
	t.set_font_size("font_size", "CheckBox", FONT_SIZE_MD)

	# ProgressBar
	var pb_bg := make_panel_style(bg_dark, border, 1, 0, 0)
	var pb_fill := make_panel_style(border_hi, border_hi, 0, 0, 0)
	t.set_stylebox("background", "ProgressBar", pb_bg)
	t.set_stylebox("fill", "ProgressBar", pb_fill)
	t.set_color("font_color", "ProgressBar", text_pri)
	t.set_font_size("font_size", "ProgressBar", FONT_SIZE_SM)

	# HSlider
	var slider_bg := make_panel_style(bg_dark, border, 1, 0, 2)
	var slider_area := make_panel_style(border_hi, border_hi, 0, 0, 2)
	var slider_hi := make_panel_style(gold, gold, 0, 0, 2)
	t.set_stylebox("slider", "HSlider", slider_bg)
	t.set_stylebox("grabber_area", "HSlider", slider_area)
	t.set_stylebox("grabber_area_highlight", "HSlider", slider_hi)

	# TabContainer
	t.set_stylebox("panel", "TabContainer", panel_sb)
	t.set_stylebox("tab_selected", "TabContainer", make_panel_style(void_dark, border_hi, 1, 6, 3))
	t.set_stylebox("tab_unselected", "TabContainer", make_panel_style(bg_dark, border, 1, 6, 3))
	t.set_stylebox("tab_hovered", "TabContainer", make_panel_style(void_dark, gold, 1, 6, 3))
	t.set_stylebox("tab_focus", "TabContainer", make_panel_style(void_dark, gold, 1, 6, 3))
	t.set_color("font_selected_color", "TabContainer", text_pri)
	t.set_color("font_unselected_color", "TabContainer", text_mut)
	t.set_color("font_hovered_color", "TabContainer", gold)
	t.set_font_size("font_size", "TabContainer", FONT_SIZE_MD)

	# ScrollBar
	var sb_track := make_panel_style(bg_dark, border, 1, 1, 1)
	var sb_grab := make_panel_style(border, border_hi, 1, 1, 1)
	t.set_stylebox("scroll", "VScrollBar", sb_track)
	t.set_stylebox("grabber", "VScrollBar", sb_grab)
	t.set_stylebox("grabber_highlight", "VScrollBar", make_panel_style(border_hi, gold, 1, 1, 1))
	t.set_stylebox("grabber_pressed", "VScrollBar", make_panel_style(void_mid, text_pri, 1, 1, 1))

	return t


static func apply_liquid_glass(
	control: Control,
	tint: Color = Color(0.10, 0.08, 0.18, 0.52),
	border: Color = Color(0.75, 0.65, 1.0, 0.45),
	corner_r: int = 6
) -> void:
	if control == null:
		return
	if control is PanelContainer or control is Panel:
		control.add_theme_stylebox_override("panel", make_glass_style(tint, border, corner_r))
	var sh := Shader.new()
	sh.code = """
shader_type canvas_item;
uniform sampler2D SCREEN_TEXTURE : hint_screen_texture, filter_linear_mipmap;
void fragment() {
	vec2 px = SCREEN_PIXEL_SIZE;
	vec2 refract_uv = SCREEN_UV + (UV - vec2(0.5)) * px * 6.0;
	vec4 bg = texture(SCREEN_TEXTURE, refract_uv, 1.5);
	vec4 base = COLOR;
	COLOR = vec4(mix(bg.rgb, base.rgb, base.a), max(base.a, 0.72));
}
"""
	var mat := ShaderMaterial.new()
	mat.shader = sh
	control.material = mat


static func make_glass_style(
	tint: Color = Color(0.10, 0.08, 0.18, 0.58),
	border: Color = Color(0.75, 0.65, 1.0, 0.42),
	corner_r: int = 6
) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = tint
	sb.border_color = border
	sb.set_border_width_all(1)
	sb.border_width_top = 2
	sb.set_corner_radius_all(corner_r)
	sb.content_margin_left = 8
	sb.content_margin_right = 8
	sb.content_margin_top = 5
	sb.content_margin_bottom = 5
	sb.shadow_color = Color(0.02, 0.01, 0.05, 0.45)
	sb.shadow_size = 4
	return sb


static func make_panel_style(
	bg: Color,
	border: Color,
	border_w: int = 1,
	pad_h: int = 6,
	pad_v: int = 4,
	corner_r: int = 4
) -> StyleBoxFlat:
	var sb := StyleBoxFlat.new()
	sb.bg_color = bg
	sb.border_color = border
	sb.border_width_left = border_w
	sb.border_width_top = border_w
	sb.border_width_right = border_w + 1
	sb.border_width_bottom = border_w + 1
	sb.corner_radius_top_left = corner_r
	sb.corner_radius_top_right = corner_r
	sb.corner_radius_bottom_left = corner_r
	sb.corner_radius_bottom_right = corner_r
	sb.shadow_color = Color(0.02, 0.01, 0.05, 0.78)
	sb.shadow_size = 2
	sb.shadow_offset = Vector2(1, 1)
	sb.border_width_bottom = border_w
	sb.content_margin_left = pad_h
	sb.content_margin_right = pad_h
	sb.content_margin_top = pad_v
	sb.content_margin_bottom = pad_v
	sb.anti_aliasing = false
	return sb


static func load_svg_texture(path: String) -> Texture2D:
	if path == "":
		return null
	if ResourceLoader.exists(path):
		return load(path) as Texture2D
	return null


static func format_time(seconds: float) -> String:
	var total := maxi(0, int(floorf(seconds)))
	var mins := total / 60
	var secs := total % 60
	return "%02d:%02d" % [mins, secs]


static func get_rarity_color(rarity: String) -> Color:
	match rarity:
		"uncommon":
			return color("rarity_uncommon", Color("#64df6b"))
		"rare":
			return color("rarity_rare", Color("#4cc9f0"))
		"epic":
			return color("rarity_epic", Color("#9d4edd"))
		"evolution":
			return color("rarity_evolution", Color("#f4c430"))
		_:
			return color("rarity_common", Color("#9aa3b8"))


static func play_click() -> void:
	var loop := Engine.get_main_loop()
	if loop is SceneTree and loop.root.has_node("AudioManager"):
		loop.root.get_node("AudioManager").play_sfx("ui_click")


static func animate_corner_reveal(control: Control, duration: float = 0.26) -> void:
	if control == null or DisplayServer.get_name() == "headless":
		return
	var shader := Shader.new()
	shader.code = """
shader_type canvas_item;
uniform float progress : hint_range(0.0, 1.0) = 0.0;
uniform vec2 grid_size = vec2(96.0, 54.0);
void fragment() {
	vec2 cell = floor(UV * grid_size) / grid_size;
	float diag = (cell.x + cell.y) * 0.5;
	float hash = fract(sin(dot(cell, vec2(12.9898, 78.233))) * 43758.5453) * 0.08;
	float threshold = diag + hash;
	if (threshold > progress * 1.12) {
		discard;
	}
	vec4 col = texture(TEXTURE, UV) * COLOR;
	if (threshold > progress * 1.12 - 0.045 && progress < 0.99) {
		col.rgb = mix(col.rgb, vec3(0.616, 0.306, 0.867), 0.55);
	}
	COLOR = col;
}
"""
	var mat := ShaderMaterial.new()
	mat.shader = shader
	mat.set_shader_parameter("progress", 0.0)
	control.material = mat
	var tw := control.create_tween()
	tw.set_pause_mode(Tween.TWEEN_PAUSE_PROCESS)
	tw.tween_method(func(v: float) -> void: mat.set_shader_parameter("progress", v), 0.0, 1.0, duration)
	tw.tween_callback(func() -> void:
		if is_instance_valid(control):
			control.material = null
	)


static func animate_pop_in(control: Control, delay: float = 0.0, duration: float = 0.18) -> void:
	if control == null or DisplayServer.get_name() == "headless":
		return
	control.pivot_offset = control.size * 0.5
	control.scale = Vector2(0.85, 0.85)
	control.modulate.a = 0.0
	var tw := control.create_tween()
	tw.set_pause_mode(Tween.TWEEN_PAUSE_PROCESS)
	if delay > 0.0:
		tw.tween_interval(delay)
	tw.tween_property(control, "scale", Vector2.ONE, duration).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
	tw.parallel().tween_property(control, "modulate:a", 1.0, duration * 0.8)
