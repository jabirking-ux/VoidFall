extends Node
## Procedural retro-arcane audio synthesizer and playback manager.
## Generates crisp AudioStreamWAV clips in-memory so VOIDFALL has zero external copyright dependencies.

const SAMPLE_RATE := 22050

var _sfx_streams: Dictionary = {}
var _players: Array[AudioStreamPlayer] = []
var _next_player: int = 0
var _music_player: AudioStreamPlayer
var _master_vol: float = 0.85
var _sfx_vol: float = 0.85
var _music_vol: float = 0.65


func _ready() -> void:
	process_mode = Node.PROCESS_MODE_ALWAYS
	for i in range(12):
		var p := AudioStreamPlayer.new()
		add_child(p)
		_players.append(p)
	_music_player = AudioStreamPlayer.new()
	add_child(_music_player)
	_build_sfx_bank()
	apply_settings()


func apply_settings() -> void:
	var s: Dictionary = SaveManager.data.get("settings", {})
	_master_vol = float(s.get("master_volume", 0.85))
	_sfx_vol = float(s.get("sfx_volume", 0.85))
	_music_vol = float(s.get("music_volume", 0.65))
	_music_player.volume_db = linear_to_db(maxf(0.001, _master_vol * _music_vol * 0.45))


func play_sfx(sfx_name: String, pitch_jitter: float = 0.08) -> void:
	if DisplayServer.get_name() == "headless":
		return
	if not _sfx_streams.has(sfx_name):
		return
	var p := _players[_next_player]
	_next_player = (_next_player + 1) % _players.size()
	p.stream = _sfx_streams[sfx_name]
	p.volume_db = linear_to_db(maxf(0.001, _master_vol * _sfx_vol * 0.65))
	p.pitch_scale = 1.0 + randf_range(-pitch_jitter, pitch_jitter)
	p.play()


func start_ambient_music(stage_id: String = "") -> void:
	if DisplayServer.get_name() == "headless":
		return
	var key := "ambient_%s" % (stage_id if stage_id != "" else "default")
	if not _sfx_streams.has(key):
		_sfx_streams[key] = _synth_ambient_loop(stage_id)
	if _music_player.stream == _sfx_streams[key] and _music_player.playing:
		return
	_music_player.stream = _sfx_streams[key]
	_music_player.play()


func stop_music() -> void:
	_music_player.stop()


func _build_sfx_bank() -> void:
	_sfx_streams["ui_click"] = _synth_chime(980.0, 1320.0, 0.045, 0.18)
	_sfx_streams["slash"] = _synth_whoosh(0.11, 0.28)
	_sfx_streams["bolt"] = _synth_chime(720.0, 340.0, 0.08, 0.20)
	_sfx_streams["hit"] = _synth_punch(170.0, 58.0, 0.065, 0.24)
	_sfx_streams["player_hurt"] = _synth_punch(130.0, 42.0, 0.18, 0.38)
	_sfx_streams["xp_pickup"] = _synth_chime(880.0, 1480.0, 0.06, 0.16)
	_sfx_streams["level_up"] = _synth_arpeggio([440.0, 554.37, 659.25, 880.0], 0.075, 0.28)
	_sfx_streams["dash"] = _synth_whoosh(0.13, 0.24)
	_sfx_streams["explosion"] = _synth_punch(110.0, 32.0, 0.26, 0.42)
	_sfx_streams["boss_spawn"] = _synth_arpeggio([110.0, 103.8, 98.0, 73.4], 0.18, 0.38)


func _soft_clip(x: float) -> float:
	return tanh(x)


func _synth_chime(freq_start: float, freq_end: float, duration: float, gain: float) -> AudioStreamWAV:
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var phase := 0.0
	for i in range(count):
		var t := float(i) / float(count)
		var freq := lerpf(freq_start, freq_end, 1.0 - pow(1.0 - t, 2.0))
		phase += TAU * freq / float(SAMPLE_RATE)
		var sample := sin(phase) * 0.68 + sin(phase * 2.0) * 0.20 + sin(phase * 3.0) * 0.08 * exp(-t * 8.0) + sin(phase * 4.0) * 0.04 * exp(-t * 10.0)
		var attack := minf(1.0, t / 0.06)
		var tail := minf(1.0, (1.0 - t) / 0.08)
		var env := attack * tail * exp(-t * 5.0) * gain
		var s16 := int(clampf(_soft_clip(sample * env), -1.0, 1.0) * 32767.0)
		bytes.encode_s16(i * 2, s16)
	return _make_wav(bytes, false)


func _synth_punch(freq_start: float, freq_end: float, duration: float, gain: float) -> AudioStreamWAV:
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var phase := 0.0
	var lp_noise := 0.0
	for i in range(count):
		var t := float(i) / float(count)
		var freq := lerpf(freq_start, freq_end, pow(t, 0.42))
		phase += TAU * freq / float(SAMPLE_RATE)
		var body := sin(phase) * 0.78 + sin(phase * 0.5) * 0.22
		lp_noise = lerpf(lp_noise, randf_range(-1.0, 1.0), 0.35)
		var transient := lp_noise * exp(-t * 24.0) * 0.35
		var attack := minf(1.0, t / 0.03)
		var tail := minf(1.0, (1.0 - t) / 0.08)
		var env := attack * tail * exp(-t * 5.5) * gain
		var s16 := int(clampf(_soft_clip((body + transient) * env), -1.0, 1.0) * 32767.0)
		bytes.encode_s16(i * 2, s16)
	return _make_wav(bytes, false)


func _synth_whoosh(duration: float, gain: float) -> AudioStreamWAV:
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var lp1 := 0.0
	var lp2 := 0.0
	var phase := 0.0
	for i in range(count):
		var t := float(i) / float(count)
		var white := randf_range(-1.0, 1.0)
		var cutoff := lerpf(0.28, 0.05, t)
		lp1 = lerpf(lp1, white, cutoff)
		lp2 = lerpf(lp2, lp1, cutoff)
		phase += TAU * lerpf(400.0, 150.0, t) / float(SAMPLE_RATE)
		var sample := lp2 * 0.75 + sin(phase) * 0.25
		var env := sin(t * PI) * exp(-t * 1.8) * gain
		var s16 := int(clampf(_soft_clip(sample * env), -1.0, 1.0) * 32767.0)
		bytes.encode_s16(i * 2, s16)
	return _make_wav(bytes, false)


func _synth_tone(freq_start: float, freq_end: float, duration: float, wave: String, gain: float) -> AudioStreamWAV:
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var phase := 0.0
	for i in range(count):
		var t := float(i) / float(count)
		var freq := lerpf(freq_start, freq_end, t)
		phase += TAU * freq / float(SAMPLE_RATE)
		var sample := 0.0
		match wave:
			"square":
				sample = 1.0 if sin(phase) >= 0.0 else -1.0
			"saw":
				sample = fmod(phase / PI, 2.0) - 1.0
			"triangle":
				sample = asin(sin(phase)) * (2.0 / PI)
			_:
				sample = sin(phase)
		var env := (1.0 - t) * gain
		var s16 := int(clampf(sample * env, -1.0, 1.0) * 32767.0)
		bytes.encode_s16(i * 2, s16)
	return _make_wav(bytes, false)


func _synth_noise_sweep(duration: float, _f1: float, _f2: float, gain: float) -> AudioStreamWAV:
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var lp := 0.0
	for i in range(count):
		var t := float(i) / float(count)
		var white := randf_range(-1.0, 1.0)
		lp = lerpf(lp, white, lerpf(0.45, 0.08, t))
		var env := (1.0 - t) * gain
		var s16 := int(clampf(lp * env, -1.0, 1.0) * 32767.0)
		bytes.encode_s16(i * 2, s16)
	return _make_wav(bytes, false)


func _synth_arpeggio(freqs: Array, step_dur: float, gain: float) -> AudioStreamWAV:
	var step_samples := int(SAMPLE_RATE * step_dur)
	var total := step_samples * freqs.size()
	var bytes := PackedByteArray()
	bytes.resize(total * 2)
	var phase := 0.0
	for idx in range(freqs.size()):
		var f := float(freqs[idx])
		for i in range(step_samples):
			var t := float(i) / float(step_samples)
			phase += TAU * f / float(SAMPLE_RATE)
			var tri := asin(sin(phase * 2.0)) * (2.0 / PI)
			var sample := sin(phase) * 0.72 + tri * 0.22
			var attack := minf(1.0, t / 0.08)
			var release := minf(1.0, (1.0 - t) / 0.12)
			var env := attack * release * exp(-t * 2.2) * gain
			var s16 := int(clampf(_soft_clip(sample * env), -1.0, 1.0) * 32767.0)
			bytes.encode_s16((idx * step_samples + i) * 2, s16)
	return _make_wav(bytes, false)


func _synth_ambient_loop(stage_id: String = "") -> AudioStreamWAV:
	var duration := 8.0
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)

	# Distinct key, tempo multiplier, and arpeggio per biome + dedicated boss track.
	var bass_roots := [110.0, 87.31, 98.0, 82.41] # Am - F - G - Em
	var arp_patterns := [
		[220.0, 261.63, 329.63, 392.0, 329.63, 261.63, 220.0, 196.0],
		[174.61, 220.0, 261.63, 349.23, 261.63, 220.0, 174.61, 164.81],
		[196.0, 246.94, 293.66, 392.0, 293.66, 246.94, 196.0, 174.61],
		[164.81, 196.0, 246.94, 329.63, 246.94, 196.0, 164.81, 146.83],
	]
	var arp_rate := 4.0
	var bass_rate := 4.0
	var pad_gain := 0.26

	if stage_id == "boss":
		# Urgent D-minor harmonic boss theme, double-time pulse
		bass_roots = [73.42, 73.42, 87.31, 69.30] # D2 - D2 - F2 - C#2
		arp_patterns = [
			[293.66, 349.23, 440.0, 554.37, 440.0, 349.23, 293.66, 277.18],
			[293.66, 440.0, 587.33, 554.37, 440.0, 349.23, 293.66, 220.0],
			[349.23, 440.0, 523.25, 698.46, 523.25, 440.0, 349.23, 329.63],
			[277.18, 349.23, 440.0, 554.37, 440.0, 349.23, 277.18, 220.0],
		]
		arp_rate = 10.0
		bass_rate = 8.0
		pad_gain = 0.34
	elif "thorn" in stage_id or "forest" in stage_id:
		# E Dorian eerie woodland
		bass_roots = [82.41, 98.0, 110.0, 92.50]
		arp_patterns = [
			[164.81, 196.0, 246.94, 329.63, 293.66, 246.94, 196.0, 164.81],
			[196.0, 246.94, 293.66, 392.0, 293.66, 246.94, 196.0, 185.0],
			[220.0, 261.63, 329.63, 440.0, 329.63, 261.63, 220.0, 196.0],
			[185.0, 220.0, 277.18, 369.99, 277.18, 220.0, 185.0, 164.81],
		]
		arp_rate = 3.0
	elif "glacial" in stage_id or "frost" in stage_id or "ice" in stage_id:
		# C# minor crystalline chimes
		bass_roots = [69.30, 82.41, 92.50, 77.78]
		arp_patterns = [
			[277.18, 329.63, 415.30, 554.37, 415.30, 329.63, 277.18, 246.94],
			[329.63, 415.30, 493.88, 659.25, 493.88, 415.30, 329.63, 277.18],
			[369.99, 440.0, 554.37, 739.99, 554.37, 440.0, 369.99, 329.63],
			[311.13, 369.99, 466.16, 622.25, 466.16, 369.99, 311.13, 277.18],
		]
		arp_rate = 4.0
	elif "ember" in stage_id or "ash" in stage_id or "crimson" in stage_id:
		# F Phrygian aggressive industrial
		bass_roots = [87.31, 92.50, 77.78, 87.31]
		arp_patterns = [
			[174.61, 185.0, 261.63, 349.23, 261.63, 185.0, 174.61, 155.56],
			[185.0, 233.08, 277.18, 369.99, 277.18, 233.08, 185.0, 174.61],
			[155.56, 196.0, 233.08, 311.13, 233.08, 196.0, 155.56, 138.59],
			[174.61, 207.65, 261.63, 349.23, 261.63, 207.65, 174.61, 155.56],
		]
		arp_rate = 6.0
		bass_rate = 6.0

	var arp_phase := 0.0
	var lp_pulse := 0.0
	for i in range(count):
		var t := float(i) / float(SAMPLE_RATE)
		var bar := int(t / 2.0) % bass_roots.size()
		var bar_t := fmod(t, 2.0) / 2.0
		var root := float(bass_roots[bar])

		# Detuned warm sub-bass with synthwave pulse.
		var bass_pulse := 0.55 + 0.45 * exp(-fmod(t * bass_rate, 1.0) * 3.5)
		var bass_f := root * 0.5
		var bass_a := sin(TAU * (bass_f - 0.35) * t)
		var bass_b := sin(TAU * (bass_f + 0.35) * t)
		var bass := (bass_a + bass_b) * 0.5 * 0.36 * bass_pulse

		# Soft filtered pulse pad (root + fifth + minor third) with slow LFO sweep.
		var lfo := 0.5 + 0.5 * sin(TAU * t * 0.25)
		var raw_pulse := sin(TAU * root * t) * 0.55 + sin(TAU * root * 1.5 * t) * 0.30 + sin(TAU * root * 1.189 * t) * 0.15
		lp_pulse = lerpf(lp_pulse, raw_pulse, lerpf(0.08, 0.24, lfo))
		var bar_env := minf(1.0, bar_t / 0.06) * minf(1.0, (1.0 - bar_t) / 0.06)
		var pad := lp_pulse * pad_gain * (0.65 + 0.35 * bar_env)

		# Melodic arpeggio.
		var step := int(t * arp_rate) % 8
		var step_t := fmod(t * arp_rate, 1.0)
		var arp_freq := float(arp_patterns[bar][step])
		arp_phase += TAU * arp_freq / float(SAMPLE_RATE)
		var arp_attack := minf(1.0, step_t / 0.06)
		var arp_env := arp_attack * exp(-step_t * 4.2)
		var arp := (sin(arp_phase) * 0.78 + sin(arp_phase * 2.0) * 0.16) * 0.20 * arp_env

		var mix := (bass + pad + arp) * 0.78
		var s16 := int(clampf(_soft_clip(mix), -1.0, 1.0) * 32767.0)
		bytes.encode_s16(i * 2, s16)
	return _make_wav(bytes, true)


func _make_wav(bytes: PackedByteArray, looping: bool) -> AudioStreamWAV:
	var wav := AudioStreamWAV.new()
	wav.format = AudioStreamWAV.FORMAT_16_BITS
	wav.mix_rate = SAMPLE_RATE
	wav.stereo = false
	wav.data = bytes
	if looping:
		wav.loop_mode = AudioStreamWAV.LOOP_FORWARD
		wav.loop_end = bytes.size() / 2
	return wav
