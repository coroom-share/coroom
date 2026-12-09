# coroom-audio: platform, realtime

## platform

Private module that holds every `cfg(target_os)` of the crate outside the backends. It picks one
operating-system module, `os`, by `cfg`: `linux` (Linux with `pipewire`), `windows` (Windows with
`wasapi`), `android` (Android with `aaudio`) or `other` (anything else), and implements the root
entry points on top of it.

| Entry point | Linux + `pipewire` | Windows + `wasapi` | Android + `aaudio` | other |
|---|---|---|---|---|
| `game_source(System)` | `AppMixSource` over `pipewire::AppStreams`, `AllExcept([])` | `wasapi::LoopbackSource` | `Unsupported` | `Unsupported` |
| `game_source(App(name))` | `pipewire::MonitorSource::app(name)` | `Unsupported` (choose by process) | `Unsupported` | `Unsupported` |
| `game_source(Process(pid))` | `Unsupported` (per-process loopback is Windows) | `wasapi::ProcessLoopbackSource` | `Unsupported` | `Unsupported` |
| per-application backend | `pipewire::AppStreams` | `wasapi::AppSessions` | `Unsupported` | `Unsupported` |
| `mic_source` | `pipewire::MicSource` | `wasapi::MicSource` | `aaudio::MicSource` | `Unsupported` |
| `playback_sink` | `pipewire::PlaybackSink` | `wasapi::PlaybackSink` | `aaudio::PlaybackSink` | `Unsupported` |
| `list_devices` | `pipewire::list_devices` | `wasapi::list_devices` | `Unsupported` (the app lists devices with `AudioManager.getDevices` and chooses by id) | `Unsupported` |

Why `System` is the per-application mix on PipeWire: it must be everything except coroom, like the
Windows loopback (which excludes this process tree). The output monitor also carries the room
voices coroom plays, which would go back to the guests as game audio (their own voice delayed, the
others twice). The monitor cannot drop one stream from the mix; the per-application mix can.

`status()` lines: the backend line of `os` (Windows adds `wasapi::process_loopback_status()`),
then on Linux a line saying single-application audio goes by its PipeWire node and per-process
loopback is Windows, then the codec line and `processing: {processing::backend_label()}`.

`ring`, `convert` and `tuning` are declared here; `ring` and `group` are used by every native
backend and by `apps`, `convert` by WASAPI and AAudio, `tuning` by AAudio. Where no backend uses
them only their tests do, so their declarations carry `allow(dead_code)` for those targets.

## platform::group

`group(streams)`: joins `(key, name, stream)` triples into one `PlayingApp` per normalised key
with all its streams, without duplicate streams, skipping empty keys, sorted by lower-case name.
Used by the PipeWire and WASAPI per-application backends.

## platform::dred

DRED decoding is only built on Linux (`opusic-c` feature `dred`).

- `AVAILABLE`: whether this binary decodes DRED (`true` on Linux).
- `Inner`: the decoder of an `OpusDecoder`: `Plain(Decoder)` or, on Linux, `Dred(Box<Dred>)`.
  - `new(decoder, deep)`: with `deep` (the voice profile) on Linux, wraps the decoder in the DRED
    decoder; otherwise plain.
  - `decoder()`: the plain Opus decoder inside.
  - `decode_dred(next, frame)`: reconstructs the lost frame from the DRED of `next`; `true` if it
    produced samples. Always `false` without DRED.

## platform::apm

The WebRTC audio processing module (Linux and Windows with `webrtc-apm`); elsewhere `Apm` is an
uninhabited type and `Apm::new` returns `Ok(None)`, so `processing` has a single code path.

- `Apm` (cheap to clone: an `Arc<webrtc_audio_processing::Processor>`).
- `Apm::new(options)`: `None` when `options.is_none()`; otherwise a processor at 48 kHz with
  high-pass filter, AEC3 (`EchoCanceller::Full`, no fixed stream delay) if
  `echo_cancellation`, high-level noise suppression if `noise_suppression`, and AGC2 (adaptive
  digital, no input volume controller) if `gain_control`. Errors as
  `Backend("WebRTC processing: …")`.
- `configure(options)`: applies `options` to the running processor (`set_config`), keeping its
  state and the render handle.
- `analyze_render(frame)`: feeds a mono render frame to the AEC.
- `process_capture(frame)`: processes a mono capture frame in place.
- `LABEL`: the processing implementation of this binary, for `processing::backend_label`:
  the WebRTC module (NS, AGC2, AEC3) and the FastEnhancer model with coroom's VAD; on Android
  with `aaudio`, the Android voice processing of `VOICE_COMMUNICATION` with the fallback for what it lacks; otherwise the
  fallback (noise gate and gain, no AEC) with coroom's VAD.

## realtime

Real-time priority for coroom's audio threads.

The device threads already have it: the PipeWire data thread through its `module-rt` (where the
callback of each coroom stream runs, since they connect with `PW_STREAM_FLAG_RT_PROCESS`), and the
thread of each WASAPI stream, which asks for MMCSS with this function. The rest are ours:
reception and decryption, capture and encoding, and queued playback. With the CPU loaded by a
game, a normal thread can wait for its turn longer than one audio frame (10 ms): that is jitter the
buffer has to absorb with more queue, or an audible gap.

- `PRIORITY`: 10, the requested `SCHED_FIFO` priority (1-99): below the PipeWire data thread,
  which sets the device pace. RealtimeKit clamps it to its maximum (20 by default).
- `promote_current_thread() -> Result<&'static str, String>`: raises the calling thread to real
  time. Returns the way it was granted, or why not. If it is not granted the thread keeps normal
  priority: audio works the same, with more jitter on a loaded machine.

## platform::realtime

- **Linux**: `SCHED_FIFO | SCHED_RESET_ON_FORK` directly if `RLIMIT_RTPRIO` allows it (`SCHED_FIFO`);
  otherwise through the `org.freedesktop.portal.Realtime` portal when `/.flatpak-info` exists
  (`MakeThreadRealtimeWithPID`, `portal Realtime`) or RealtimeKit on the system bus
  (`MakeThreadRealtime`, `RealtimeKit`), as PipeWire does. Before asking, `RLIMIT_RTTIME` is
  lowered to the maximum they accept (`RTTimeUSecMax`; RealtimeKit and the portal grant nothing
  without it): a thread that hogs the CPU loses the priority instead of hanging the machine. The
  priority is clamped to `MaxRealtimePriority`.
- **Windows** (`wasapi`): MMCSS task `Pro Audio` (`AvSetMmThreadCharacteristicsW`) with
  `AVRT_PRIORITY_HIGH`; the handle stays with the thread and Windows releases it when the thread
  ends.
- **Android** (`aaudio`): the device thread is the AAudio callback thread, which the system already
  runs as `SCHED_FIFO`; ours move to the nice value of an application's audio threads,
  `THREAD_PRIORITY_AUDIO` (−16, as `Process.setThreadPriority`), which Android allows without
  privileges. Neither RealtimeKit nor the portal exist there.
- Elsewhere: an error saying the platform has no real-time priority.
