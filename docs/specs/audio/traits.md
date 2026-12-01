# coroom-audio: source, sink, GameCapture

## source

`AudioSource: Send`: source of PCM audio frames. It is `Send` because each source lives in its
own audio thread (`audio-cap`, `voice-cap`).

| Method | Contract |
|---|---|
| `format()` | format of the frames it delivers |
| `start(config)` | opens the device and starts capturing |
| `read(out)` | waits for the next 10 ms frame and leaves it in `out` (resized to `AudioFormat::samples_per_frame`, its capacity reused) |
| `stop()` | stops capturing and releases the device |
| `describe()` | what it captures, in words (default: `audio source`) |
| `set_app_filter(filter)` | changes which applications are sent, while running; `false` if this source does not split by application (the whole system, one device), and then nothing changes (default) |
| `platform_processing()` | voice processing the system already applies to what it delivers: before `start`, what will be requested; after it, what the device granted. Default `PlatformProcessing::NONE` |
| `read_frame(buffer)` | like `read`, in floating point (`[-1, 1]`); returns the samples written. `BufferTooSmall` if `buffer` is shorter than a frame. A convenience: the pipeline uses `read` |

## sink

`AudioSink: Send`: playback sink. `wait_ready` (or, if it is not called, `write`) blocks while the
device has more than its target latency queued, so the writing thread (`audio-play`) runs at the
pace of the device.

| Method | Contract |
|---|---|
| `format()` | the format it accepts |
| `start(config)` | opens the device |
| `wait_ready()` | waits until the device accepts one more frame. Playback calls it before taking the frame out of the jitter buffer and decoding it, so what plays is the newest and `write` no longer waits. Default: does not wait (and `write` blocks) |
| `write(samples)` | queues one frame (interleaved samples in `format`) and returns when it will play |
| `supports_pull()` | whether it supports on-demand playback (default `false`) |
| `start_pull(config, render)` | opens the device on demand: the device itself calls `render` from its thread exactly when it needs each frame, instead of taking it from a queue filled one frame earlier with `write`. What plays is decided at the last moment and the queue disappears. Default: `Unsupported("this output does not play on demand")` |
| `check()` | on demand: the error if the device stopped (default `Ok`) |
| `device_counters()` | underruns and overruns of the device (or its queue) since `start` (default: none) |
| `stop()` | releases the device |
| `describe()` | where it plays, in words (default: `audio output`) |

## GameCapture

`GameCapture`: which game audio the host captures (`coroom host --audio`).

| Variant | Meaning | `Display` |
|---|---|---|
| `None` | no game audio | `no game audio` |
| `System` | everything that plays except coroom: on PipeWire, the mix of every application (`apps::AppMixSource`); on WASAPI, the loopback of everything except this process tree (before Windows 10 20348, the whole default output) | `system output` |
| `App(name)` | one application only, by name (PipeWire: `application.name` or `node.name`) | `application "{name}"` |
| `Process(pid)` | one process and its children only (WASAPI per-process loopback; Windows 10 20348+) | `process {pid} and its children` |
| `Apps(filter)` | the mix of the applications the filter selects (`apps::AppMixSource`), the same on every platform; coroom never enters | `all applications`, `all applications except a, b` or `only a, b` |

## Platform entry points

Implemented in the private `platform` module (see [platform](platform.md)) and re-exported at the
root.

- `game_source(spec) -> Result<Option<Box<dyn AudioSource>>, AudioError>`: the platform game
  audio source; `Ok(None)` for `GameCapture::None`. `Apps(filter)` is always an `AppMixSource`
  over the platform per-application backend.
- `playing_apps()`: applications playing audio now, without coroom, sorted by name.
- `mic_source(device)`: the platform microphone (`None`: the system one).
- `playback_sink(device, format)`: the platform output in `format` (`None`: the system one).
- `list_devices()`: audio devices of the platform.
- `status()`: audio state lines for `coroom doctor`: backend, codec (libopus version, 10 ms
  frames, whether DRED is available), voice processing and, on Windows, per-process loopback.
