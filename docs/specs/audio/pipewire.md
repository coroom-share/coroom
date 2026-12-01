# coroom-audio: pipewire

## pipewire

Audio through native **PipeWire** on Linux (feature `pipewire`; no ALSA, PulseAudio nor `cpal`).
The module carries `#![cfg(target_os = "linux")]`.

Each source or sink opens a PipeWire `Stream` in its own thread (`pipewire-audio`), with the same
pattern as video capture (`coroom-capture`): `MainLoop` + `Context` + `Core` per thread, a
`pipewire` channel to stop it, and the `process` callback copying between the PipeWire buffer and a
ring shared with the session audio thread (`audio-cap`, `voice-cap`, `audio-play`). The ring is
reserved at opening: the callback does not allocate.

- **Format**: `SPA_AUDIO_FORMAT_S16LE` at 48 kHz with the requested channels (FL, FR or MONO); the
  PipeWire adapter converts if the device uses another. Requested `node.latency` of
  `PLAYBACK_LATENCY` and `CAPTURE_LATENCY` (128 frames, 2.7 ms): the pipeline stays in 10 ms
  frames, but the graph quantum is smaller and what is written or read waits less in the device.
- **What the graph asks for**: on each playback cycle exactly the frames it requests are written
  (`pw_buffer.requested`): what the quantum lacks, minus what is still queued from the previous
  cycle. Always writing a 480-frame frame left a queue in the stream: with `480/48000` the quantum
  is 256 (PipeWire rounds down to a power of two), the graph asked for 32-256 frames, the callback
  skipped 2-4 cycles (with quantum 128, gaps of 18-21 ms between callbacks), what was written
  played up to 4.7 ms after `played_at` said, and lowering `node.latency` removed nothing. With
  the exact request the queue is zero and what is written plays at the `pw_time.delay` of the
  cycle. Requires PipeWire ≥ 0.3.49.
- **Real time**: streams connect with `PW_STREAM_FLAG_RT_PROCESS`, so `process` runs on the
  PipeWire data thread, which already has real-time priority (`module-rt`, with RealtimeKit or the
  portal), instead of on this thread's main loop, which competed with the rest of the system and
  added jitter. The callback neither allocates nor waits.
- **Capture stamps**: each captured buffer is dated with the graph times (`pw_time.now` of the
  cycle and `pw_time.delay` to the device, compared with `pw_stream_get_nsec`), not with the ring
  arrival.
- Without a running PipeWire server, `start` fails with `AudioError::Unsupported` and the reason.

| Item | Value / behaviour |
|---|---|
| `CONNECT_TIMEOUT` | 3 s: the longest the PipeWire thread may take to connect the stream |
| `PLAYBACK_LATENCY` | `128/48000` (2.7 ms). PipeWire rounds the quantum **down** to a power of two (480 → 256, 240 → 128, 128 → 128). Measured with PipeWire 1.6.9 and USB headphones (graph quantum 1024, minimum 32, ALSA node with `api.alsa.headroom = 512` and period 512): `pw_time.delay` to the device 16.0 ms with 480 and 13.33 ms with 240 or 128; the remaining 10.67 ms are the ALSA node headroom, outside coroom. The callback runs every quantum and asks the session for a 10 ms frame every four cycles (`Pull` spreads the frame over quanta) |
| `CAPTURE_LATENCY` | `128/48000`. The 10 ms frame is complete at the same 10 ms from its first sample, but the piece completing it arrives earlier: on the same machine reading a frame (p50) dropped from 12.7 to 11.3 ms on the output monitor and from 28.7 to 24.7 ms on the microphone. With quanta smaller than a frame several pieces arrive per frame; the ring joins them |

## pipewire::stream

- `backend(what)`: `Backend("PipeWire: …")`. `no_daemon(err)`: `Unsupported` explaining that
  PipeWire could not be reached and asking whether the server is running.
- `valid_name(name)`: `NoSuchDevice` for an empty name or one with a NUL byte.
- `Kind`: `Capture { capture_sink, role }` or `Playback`.
- `Running { quit, thread }`: a stream running in its thread; `stop` (also on drop) sends quit and
  joins.
- `StreamData`: what the callback needs. `process` runs on the PipeWire data thread (`RT_PROCESS`)
  and the other events on the main loop: `param_changed` only touches `info`, which `process` does
  not read, and the shared ring (as in the `pipewire-rs` examples).
- `format_param(format)`: the serialized `EnumFormat` pod (S16LE, 48 kHz, channels and positions).
- `cycle_timing(stream) -> Option<(age, delay)>`: times of the current graph cycle: how long ago
  they were computed (`pw_time.now` against `pw_stream_get_nsec`, both monotonic) and the delay to
  the device (`pw_time.delay` converted with the graph rate; negative counts as zero). `None`
  until the graph gives them. `pw_stream_get_nsec` exists since PipeWire 1.1.0 (`\since 1.1.0` in
  `stream.h`): with the 0.3.65 library of Debian 12 the crate does not link; with 1.4.2 it does.

## pipewire::process

`process(stream, data)`:

- Capture: **every** ready buffer, not only one: the output monitor (`stream.capture.sink`) skips
  graph cycles (measured: two quanta between callbacks 4, 14 and 37 times in 10 s with
  `node.latency` 480, 240 and 128; the microphone never), and then two buffers are waiting; with
  one per callback the other stayed queued (latency) or was lost. The last sample of a buffer was
  captured `delay` before the cycle instant; the first, also the buffer duration earlier. With two
  buffers, the ring keeps the stamp of the last one (the newest sample), which is the valid one.
  On the output monitor `pw_time.delay` is always 0 (the microphone gives it: 16 or 13.3 ms): game
  audio has no device delay to subtract.
- Playback: writes what the graph requests in this cycle (0 when it does not say: one frame),
  capped by the buffer. What is written now plays after the graph delay to the device, minus the
  time since it was measured (writing exactly what is requested leaves no queue in the stream to
  add); without a measurement yet (first cycles), the duration being written. That delay is
  stored in `delay_us`. It writes in pieces of at most one frame (the quantum may be larger if the
  graph ignores the requested latency): each piece plays after the earlier ones of the same cycle.
  Samples come from `Pull` on demand or from the ring.

## pipewire::run

- `run_stream(...)`: body of the `pipewire-audio` thread: connects to PipeWire, sets
  `media.type = Audio`, `media.category` (`Capture`/`Playback`), `media.role` (`Game`,
  `Communication`), `node.latency`, `application.name = coroom` and `node.name`
  (`coroom-capture`/`coroom-playback`); `stream.capture.sink = true` for the output monitor;
  `target.object` for a chosen node. The game capture sets `state.restore-props = false` so the
  session manager (WirePlumber, `restore-stream`) does not apply a volume saved from another time
  (every coroom capture with role `Game` shares the entry): game audio leaves at the stream's own
  gain, 1, as on Windows; each guest decides the volume. A state error fails the ring with the
  message; `Unconnected` is `DeviceLost`; a negotiated format other than S16LE at 48 kHz with the
  requested channels is `Unsupported`. Connects with `AUTOCONNECT | MAP_BUFFERS | RT_PROCESS`.
- `spawn(kind, format, target, shared, pull)`: starts the thread and waits up to `CONNECT_TIMEOUT`
  for it to connect.

## pipewire::sources, pipewire::sink

- `MonitorSource`: `system()` captures what plays on the default output (the sink monitor,
  `media.category = Capture`, `stream.capture.sink = true`); `app(name)` the playback node
  (`Stream/Output/Audio`) of an application, found in the registry by `application.name`,
  `application.process.binary` or `node.name` (case-insensitive substring) and linked with
  `target.object` = its `object.serial`. Describes itself as `application "name" (PipeWire)` or
  `default output monitor (PipeWire)`.
- `MicSource::new(device)`: the default microphone or the node `--mic NAME` (`target.object`,
  role `Communication`). `microphone "name" (PipeWire)` / `default microphone (PipeWire)`.
- `PlaybackSink::new(device, format)`: playback (`media.category = Playback`, `media.role = Game`)
  on the default output or `--speaker NAME`. By default **on demand** (`start_pull`): `process`
  asks the session for the frame exactly when the graph needs it, with no ring in between, and it
  plays at "now + the graph delay". With `write`, the frame goes through the ring and plays also
  after what is in it. `output "name" (PipeWire)` / `default output (PipeWire)`.

## pipewire::registry, pipewire::apps

`registry`: the registry walk. `apps`: what is built on it (`resolve_app`, `app_display_name`,
`is_own`, `AppStreams`, `list_devices`).


- `Node`: an audio node of the registry (class, name, description, application, binary, pid,
  serial). `Defaults { sink, source }`: system output and microphone (`node.name`) from the PipeWire
  `default` metadata.
- `default_name(value)`: the `node.name` of a `default` metadata value (`{"name":"…"}`).
- `enumerate_with_defaults()`: one full registry walk: audio nodes and the defaults. Two rounds of
  `sync`: the first brings the objects (and binds the metadata), the second the properties of the
  bound metadata; bounded by `CONNECT_TIMEOUT`.
- `resolve_app(name)`: `target.object` of the playback node of application `name`;
  `NoSuchDevice` listing what is playing now (or saying nothing plays).
- `app_display_name(app, binary, name)`: `application.name`, except for the generic pipewire-alsa
  wrapper (`ALSA plug-in [player.bin]`), which says nothing to the user: then the executable name
  without path or extension (`.exe`, `.bin`, `.x86_64`, `.sh`), the bracketed name, or the node
  name.
- `is_own(node)`: whether the node is coroom's (by process id, or by name: under Flatpak the pid
  differs).
- `AppStreams`: per-application audio with PipeWire: each playback stream of an application, keyed
  by its first non-empty of application, binary and node name, linked by `object.serial`.
- `list_devices()`: sinks, sources and applications with audio, marking the defaults.
