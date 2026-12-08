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


func start_ambient_music() -> void:
	if DisplayServer.get_name() == "headless":
		return
	if _music_player.playing:
		return
	if not _sfx_streams.has("ambient_loop"):
		_sfx_streams["ambient_loop"] = _synth_ambient_loop()
	_music_player.stream = _sfx_streams["ambient_loop"]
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


func _synth_chime(freq_start: float, freq_end: float, duration: float, gain: float) -> AudioStreamWAV:
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var phase := 0.0
	for i in range(count):
		var t := float(i) / float(count)
		var freq := lerpf(freq_start, freq_end, 1.0 - pow(1.0 - t, 2.0))
		phase += TAU * freq / float(SAMPLE_RATE)
		var sample := sin(phase) * 0.75 + sin(phase * 2.0) * 0.25
		var attack := minf(1.0, t * 25.0)
		var env := attack * exp(-t * 5.5) * gain
		var s16 := int(clampf(sample * env, -1.0, 1.0) * 32767.0)
		bytes.encode_s16(i * 2, s16)
	return _make_wav(bytes, false)


func _synth_punch(freq_start: float, freq_end: float, duration: float, gain: float) -> AudioStreamWAV:
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var phase := 0.0
	for i in range(count):
		var t := float(i) / float(count)
		var freq := lerpf(freq_start, freq_end, pow(t, 0.45))
		phase += TAU * freq / float(SAMPLE_RATE)
		var body := sin(phase) * 0.8 + sin(phase * 0.5) * 0.2
		var transient := randf_range(-0.35, 0.35) * exp(-t * 28.0)
		var env := exp(-t * 6.0) * gain
		var s16 := int(clampf((body + transient) * env, -1.0, 1.0) * 32767.0)
		bytes.encode_s16(i * 2, s16)
	return _make_wav(bytes, false)


func _synth_whoosh(duration: float, gain: float) -> AudioStreamWAV:
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var lp := 0.0
	var phase := 0.0
	for i in range(count):
		var t := float(i) / float(count)
		var white := randf_range(-1.0, 1.0)
		lp = lerpf(lp, white, lerpf(0.32, 0.06, t))
		phase += TAU * lerpf(420.0, 160.0, t) / float(SAMPLE_RATE)
		var sample := lp * 0.7 + sin(phase) * 0.3
		var env := sin(t * PI) * exp(-t * 2.2) * gain
		var s16 := int(clampf(sample * env, -1.0, 1.0) * 32767.0)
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
			var sample := (sin(phase) * 0.7 + (1.0 if sin(phase * 2.0) > 0.0 else -1.0) * 0.2)
			var env := (1.0 - t * 0.65) * gain
			var s16 := int(clampf(sample * env, -1.0, 1.0) * 32767.0)
			bytes.encode_s16((idx * step_samples + i) * 2, s16)
	return _make_wav(bytes, false)


func _synth_ambient_loop() -> AudioStreamWAV:
	var duration := 4.0
	var count := int(SAMPLE_RATE * duration)
	var bytes := PackedByteArray()
	bytes.resize(count * 2)
	var bass_notes := [110.0, 110.0, 87.31, 98.0]
	var arp_notes := [220.0, 261.63, 329.63, 392.0, 329.63, 261.63, 220.0, 196.0]
	for i in range(count):
		var t := float(i) / float(SAMPLE_RATE)
		var bar := int(t) % bass_notes.size()
		var step := int(t * 4.0) % arp_notes.size()
		var step_t := fmod(t * 4.0, 1.0)
		var bass := sin(TAU * float(bass_notes[bar]) * 0.5 * t) * 0.38
		var arp_env := exp(-step_t * 4.5)
		var arp := sin(TAU * float(arp_notes[step]) * t) * 0.22 * arp_env
		var pad := sin(TAU * float(bass_notes[bar]) * t) * 0.16 + sin(TAU * float(bass_notes[bar]) * 1.5 * t) * 0.10
		var mix := (bass + arp + pad) * 0.42
		var s16 := int(clampf(mix, -1.0, 1.0) * 32767.0)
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
