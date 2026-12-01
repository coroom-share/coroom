# coroom-audio: root, format, error, device, pcm

## root

Every item below is re-exported at the crate root (`coroom_audio::*`); the files are private.

| Constant | Value |
|---|---|
| `SAMPLE_RATE_HZ` | 48 000: sample rate of the whole audio pipeline |
| `FRAME_DURATION_MS` | 10: duration of an audio frame, in ms |
| `FRAME_DURATION` | 10 ms as a `Duration` |
| `SAMPLES_PER_CHANNEL` | 480: samples per channel of one frame at 48 kHz |
| `MAX_FRAME_SAMPLES` | 960: samples of the largest frame (stereo) |
| `DEVICE_LATENCY` | 10 ms: device latency requested by default (`node.latency = 480/48000` in PipeWire) |

## format

- `AudioFormat { sample_rate_hz, channels }`: format of the frames a source delivers (rate in Hz,
  number of interleaved channels).
  - `AudioFormat::GAME`: stereo at 48 kHz, the game audio format. `AudioFormat::VOICE`: mono at
    48 kHz, the voice format.
  - `samples_per_frame()`: samples (all channels added) of one `FRAME_DURATION_MS` frame (480
    mono, 960 stereo).
  - `duration_of(samples)`: duration of `samples` interleaved samples (channels and rate taken as
    at least 1).
- `AudioConfig { format, device, latency }`: configuration of a capture or playback stream. The
  backend converts if the device uses another format; `device: None` is the system one; `latency`
  is the requested device latency.
  - `AudioConfig::game()`: game stereo on the default device; `AudioConfig::voice()`: voice mono
    on the default device (both with `DEVICE_LATENCY`).
  - `with_device(device)`: the same configuration on `device`.
- `Captured { samples, captured_at, channels }`: a captured frame: interleaved samples written to
  the buffer, the instant (local monotonic clock) when the **first** sample of the frame was
  captured, and the channel count.
- `Played { played_at_estimate }`: a frame handed to the playback device: when its first sample
  will be heard (now, plus what is already queued, plus the estimated device latency).

## error

`AudioError`: error of an audio backend. Messages are in English.

| Variant | Meaning | `Display` |
|---|---|---|
| `DeviceLost` | the device or the source process no longer exists | `the audio device no longer exists` |
| `BufferTooSmall { needed, available }` | the buffer has no room for a whole frame (samples needed, samples available) | `audio buffer too small: {needed} samples needed and {available} available` |
| `Unsupported(String)` | not possible on this platform or with these options (the text says why) | `audio unavailable: {what}` |
| `NoSuchDevice(String)` | no device with that name | `there is no audio device called "{name}"` |
| `Stopped` | the source or sink is not running (or already stopped) | `the audio stream is not running` |
| `Codec(String)` | Opus codec error | `Opus error: {what}` |
| `Backend(String)` | internal backend error | `audio backend error: {what}` |

`AudioError` is `Clone + PartialEq + Eq` and implements `std::error::Error` (no source).

## device

- `PlatformProcessing { echo_cancellation, noise_suppression, gain_control }`: voice processing
  the system already applies to what a source delivers (`AudioSource::platform_processing`): on
  Android, the AAudio `VOICE_COMMUNICATION` capture preset. coroom's processing removes what is
  already done (`processing::ProcessingOptions::without_platform`) so it is not applied twice:
  two gain controls fight each other, and a noise gate behind the system suppression cuts
  syllables. `PlatformProcessing::NONE`: the system processes nothing (PipeWire, WASAPI, the
  synthetic sources); it is also the `Default`.
- `DeviceCounters { underruns, overruns }`: times the playback device (or its queue) ran out of
  audio and played silence, and times what was written did not fit and audio was lost
  (`AudioSink::device_counters`).
- `Render = Box<dyn FnMut(&mut [i16], Instant) + Send>`: what an on-demand device asks for
  (`AudioSink::start_pull`): fill one frame (interleaved samples in `AudioSink::format`) whose
  first sample will play at the given instant.
- `DeviceKind`: `Source` (input, a microphone), `Sink` (output: speakers, headphones),
  `Application` (the stream of an application that plays, capturable by name).
- `DeviceInfo { name, description, kind, default }`: an audio device as `coroom doctor` lists it:
  the name used to choose it (`--mic`, `--speaker`, `--audio app`), a description for people, its
  kind and whether it is the system default.

## pcm

- `i16_to_f32(input, output)`: `i16` to floating point in `[-1, 1)` (divides by 32 768); stops
  at the shorter slice.
- `f32_to_i16(input, output)`: floating point to `i16`, multiplying by 32 768, rounding and
  saturating to `[-32 768, 32 767]`.
- `rms_dbfs(samples)`: RMS level in dBFS; −120 for an empty slice or an energy at or below
  1e-12 (silence).
