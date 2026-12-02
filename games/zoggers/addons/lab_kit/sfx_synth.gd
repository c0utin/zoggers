class_name LabSfxSynth
extends Node
## Zero-asset procedural SFX synthesizer using AudioStreamGenerator (mobile & web friendly).

const MIX_RATE := 22050.0

var _player: AudioStreamPlayer
var _playback: AudioStreamGeneratorPlayback


func _ready() -> void:
	_player = AudioStreamPlayer.new()
	var gen := AudioStreamGenerator.new()
	gen.mix_rate = MIX_RATE
	gen.buffer_length = 0.30
	_player.stream = gen
	_player.volume_db = -10.0
	add_child(_player)


func play_tone(freq_hz: float, duration_sec: float = 0.09, slide_hz: float = 0.0, volume: float = 0.35) -> void:
	if _player == null:
		return
	if not _player.playing:
		_player.play()
	_playback = _player.get_stream_playback() as AudioStreamGeneratorPlayback
	if _playback == null:
		return
	var total_frames := mini(int(MIX_RATE * duration_sec), _playback.get_frames_available())
	var phase := 0.0
	for i in range(total_frames):
		var t := float(i) / maxf(1.0, float(total_frames))
		var env := (1.0 - t) * (1.0 - t)
		var f := lerpf(freq_hz, freq_hz + slide_hz, t)
		phase += TAU * f / MIX_RATE
		var sample := sin(phase) * env * volume
		_playback.push_frame(Vector2(sample, sample))


func play_claim(combo_step: int = 0) -> void:
	var base := 410.0 + float(mini(combo_step, 8)) * 52.0
	play_tone(base, 0.08, 125.0, 0.32)


func play_cascade(wave_depth: int = 1) -> void:
	var pentatonic := [523.25, 587.33, 659.25, 783.99, 880.0, 1046.5]
	var freq: float = pentatonic[mini(maxi(0, wave_depth), pentatonic.size() - 1)]
	play_tone(freq, 0.11, 140.0, 0.36)


func play_perk() -> void:
	play_tone(659.25, 0.13, 220.0, 0.36)


func play_rival() -> void:
	play_tone(205.0, 0.09, -45.0, 0.28)


func play_win() -> void:
	play_tone(523.25, 0.18, 310.0, 0.40)


func play_lose() -> void:
	play_tone(240.0, 0.20, -110.0, 0.35)
