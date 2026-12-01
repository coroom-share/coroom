# coroom-session: falling back to the system's default audio device (`remote::audio::fallback`)

B5: when the room's microphone or output stops (or does not open), the session first moves to the
system's default device by itself; the room shows "Audio device lost." with "Choose" until the user
picks a device.

- `device_lost(core, control, output)`: called next to `AudioIssue::MicLost`/`MicUnavailable`
  (voice loop) and `lose_speaker` (output). Emits `Trouble::AudioDeviceLost { output, fell_back:
  false }` (active), then, once per loss, opens the default device on an `audio-fallback` thread and
  hands it over with `replace_mic` / `replace_speaker` (same path as a user's switch). A default that
  does not open is logged; the loss stays.
- `device_adopted(core, control, output)`: called when a loop adopts a new device. The fallback's
  own device re-emits the trouble with `fell_back: true` (still active: the chosen device is
  gone); any other device (the user chose) clears it (`active: false`).
- `Fallback { lost, pending }` per side in `ControlInner` (`mic_fallback`, `speaker_fallback`).
- `Defaults { mic, output }` (`OpenMic`, `OpenOutput`): how to open the default devices.
  `AudioControl::fall_back_to_system_devices()` sets the platform ones (`mic_source(None)`,
  `playback_sink(None, format)`); `Core::new` does it outside this crate's unit tests, which set
  fakes with `set_defaults` or none (no fallback, only the trouble).
- Known race: a user's switch while the fallback is still opening may be replaced by the default a
  moment later; the trouble still ends cleared or with `fell_back: true`.

Tests (`audio/tests/fallback.rs`): a lost mic falls back to the default, voice goes on, the user's
choice clears the notice; without a default the loss stays and is said once.
