# coroom-audio: aaudio

## aaudio

Audio through **AAudio** on Android (feature `aaudio`), with the `ndk` 0.9 bindings to NDK API 28:
Android 9 or later (usage, content type and input preset are from that version). It is the
Android guest: the output of the game and the voices, and the microphone. The module carries
`#![cfg(target_os = "android")]`.

Devices are chosen by their Android id (`AudioDeviceInfo.getId()`, as text); AAudio does not
enumerate devices, so the app gives the list. The platform-independent math lives in
`platform::tuning` (tested on the host).

| Item | Value / behaviour |
|---|---|
| `STOP_TIMEOUT` | 200 ms: the longest to wait for a stream to stop before closing it |
| `REOPEN_BACKOFF` | 1 s: if a stream reopened after a disconnection is lost again before this, it is not reopened again: the error is reported (the session waits for another device to be chosen) instead of reopening in a loop |
| `VOICE_COMMUNICATION` | what Android says it does with that preset ("uses echo cancellation and gain control if available", `MediaRecorder.AudioSource`), with the noise suppression that comes with it on devices: all three `true` |

## aaudio::stream

- `backend(what)`: `Backend("AAudio: …")`. `open_error(err, output)`: why a stream did not open, in
  words: the audio service not answering (`NoService`); for the microphone, a hint about the
  microphone permission (granted in the Android app settings); otherwise the output error.
- `monotonic_ns()`: current monotonic clock in ns (that of AAudio stamps and of `Instant`).
- `frame_count(result)`: frames of an AAudio call that returns them (`read`,
  `setBufferSizeInFrames`): `ndk` 0.9 reports any non-zero result as an error, frames included
  (`tuning::frames_or_error`).
- `device_id(device)`: the Android id of `device` (`None`: the system one); `NoSuchDevice` if it is
  not a positive number.
- `Owned`: an open AAudio stream that can move between threads. Dropping it requests stop, waits
  (up to `STOP_TIMEOUT`) to leave `Stopping` (the callback no longer runs; disconnected or already
  stopped returns at once), and then `AudioStream` closes it.
- `Granted`: what the stream granted at opening: the sample format (converted by `DeviceFormat`),
  frames per burst (0 if unknown), buffer capacity and size at start, sharing and performance
  modes, device id.
- `Spec { output, format, device_id }`; `builder(spec, sharing, callbacks)`: low latency, the
  given sharing, `PCM_I16` at 48 kHz with the format channels. Output: usage `GAME`, content
  `MOVIE` (a game soundtrack with voices; `SPEECH` if mono). Input: preset `VOICE_COMMUNICATION`.
- `granted(stream)`: what the stream granted, or why it does not serve: another rate fails (no
  resampling, as on WASAPI); `PCM_Float` is accepted and converted; other sample types fail.
- `open_stream(spec, sharing, callbacks)`: opens with the first sharing mode AAudio accepts (the
  callbacks are created anew for each attempt: the builder keeps them).

## aaudio::render, aaudio::playing

`playing` holds `Playing` (a running playback stream: lost, reason, counters, buffer logging)
and `add` for counters.


- `StreamStatus { lost, xruns, buffer_frames }`: state a playback stream shares with its callbacks:
  the error callback fired (almost always a disconnection: close and reopen), the stream xruns
  (`getXRunCount`) at the last callback, and the buffer size (changed by the callback).
- `Renderer`: the playback data callback. `pull` is shared by every stream opened (it survives a
  reopening); `shared` is the source with the queue and always holds the counters; `granted` is set
  after opening and before starting; `scratch` is one frame of ours (no allocation in the
  callback); `measured` is the last delay measured with the device stamp.
- `callback_bytes(data, len)`: the byte slice AAudio gives the callback.
- `render(stream, data, frames)`: every time the xruns rise, one more burst of buffer
  (`BufferTuner`, inside the callback, like Oboe's `LatencyTuner`). When the first frame of this
  callback plays: by the device stamp (`AAudioStream_getTimestamp` with `CLOCK_MONOTONIC`, the
  `Instant` clock on Android: frame `frame_position` played at `time_nanoseconds`, so the next one
  written, `AAudioStream_getFramesWritten`, plays the frame difference later; it includes the
  buffer, the mixer and the device delay to the speaker); without a stamp yet, the last
  measurement or, at the beginning, what is in the buffer. On demand the `Pull` lock is only taken
  elsewhere when switching streams, with this one stopped; if busy anyway, the callback writes
  silence. It writes in pieces of at most one frame, each playing after the earlier ones.

## aaudio::sink, aaudio::open

`PlaybackSink` is declared in `aaudio/mod.rs`; `open` opens one output stream with its callbacks
and `sink` holds the rest.


`PlaybackSink::new(device, format)`: output stream in **low latency**, **exclusive** (MMAP, without
the system mixer) and, if the system does not grant it, shared. It runs **on demand**
(`start_pull`): the AAudio callback, on the device thread (already with audio priority,
`SCHED_FIFO`), asks the session for each frame exactly when it needs it (`Pull` spreads each 10 ms
frame over the bursts). With `write`, the callback takes from the ring (the delay is set by the
callback from the device stamp; `latency` is not used).

- The buffer starts at **one burst** and grows one burst each time the stream xrun count rises, up
  to its capacity; those xruns are part of `device_counters`.
- **Disconnection** (headphones out, a switch to Bluetooth: `AAUDIO_ERROR_DISCONNECTED` in the
  error callback): the error callback only marks it; the stream is closed from the session thread
  (`check`, or the microphone read), never from the callback, and **reopened on the new default
  device** with the same `Render`. If it does not open, or is lost again right away
  (`REOPEN_BACKOFF`), the error goes the usual way (`AudioIssue` in the session).
- `with_stream(op)`: `op` on the running stream, reopening it once if it was lost.
- Counters add those of the reopened streams since the last `start`.
- Describes itself as `output {id} (AAudio)` or `default output (AAudio)`.

## aaudio::mic, aaudio::recording

`recording` holds `Recording`, the running capture stream, and its reads.


`MicSource::new(device)`: input stream with the **`VOICE_COMMUNICATION`** preset, so Android applies
its echo cancellation, noise suppression and gain (if the device has them: AAudio does not say if
it applied them; `platform_processing` declares it and the app can correct it with
`with_platform_processing`). Low latency, **shared**: exclusive mode (MMAP) skips the preprocessing
effects. Mono at 48 kHz in `PCM_I16`; each `read` is a blocking 10 ms read dated with the device
stamp. Without the `RECORD_AUDIO` permission (the Kotlin app asks for it) AAudio does not open the
stream: the error says so.

- `with_platform_processing(processing)`: what the system really applies, if the app knows it (for
  example with `AcousticEchoCanceler.isAvailable()`, `NoiseSuppressor.isAvailable()` and
  `AutomaticGainControl.isAvailable()`): it overrides what the preset declares.
- `platform_processing()`: that override; otherwise `NONE` if the stream opened without the preset,
  and `VOICE_COMMUNICATION` before opening (what will be requested) or with it.
- `Recording::read`: if the thread fell behind, the oldest is dropped (`capture_backlog`, one
  overrun); then a read of up to `SILENCE_AFTER`; without a stamp yet, what was read just arrived;
  a short read is completed with silence (one underrun). A disconnection reopens the default
  microphone as playback does. `stop` logs the underruns and overruns at debug level.
- Describes itself as `microphone {id} (AAudio)` or `default microphone (AAudio)`.
