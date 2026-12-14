# coroom-audio: wasapi

## wasapi

Audio through **WASAPI** on Windows (feature `wasapi`) with the crate `wasapi` 0.26 (MIT,
maintained: published October 2026, on `windows` 0.62 like the rest of the project). The module
carries `#![cfg(target_os = "windows")]`. It cannot run on the Linux CI; it is checked with
`cargo check --target x86_64-pc-windows-msvc` and on Windows.

Everything is **event-driven shared mode**. The microphone and playback open in the **low-latency
shared mode** of `IAudioClient3` (`open_shared`): the engine is asked for its periods for the format
(`GetSharedModeEnginePeriod`) and the stream is initialised with the **minimum**
(`InitializeSharedAudioStream`; 2-3 ms instead of the default 10 ms period), first with our `S16LE`
at 48 kHz and, if the engine does not accept it without converting (that mode does not allow
`AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM`), with its **mix format** (32-bit float with the device
channels, almost always), converted by us (`platform::convert::DeviceFormat`; only if it mixes at
48 kHz: we do not resample). If neither works (a Windows without `IAudioClient3`, a 44.1 kHz mix),
the classic shared mode of `IAudioClient::Initialize` with automatic conversion and the default
period. The period obtained is logged at opening. Loopback (device or per-process) needs the
`Initialize` flags and stays in classic mode. Each stream lives in its thread (`wasapi-audio`),
which initialises COM (MTA), waits for the device events and copies between its buffer and the ring
shared with the session audio thread (as the PipeWire backend).

Playback is **on demand** by default (`AudioSink::start_pull`): on each event the device buffer is
filled up to the `pacing::Pacing` level (one engine period, the one obtained at opening, plus the
margin measured on the events themselves) asking the session for the frames at that moment (`Pull`
spreads each 10 ms frame over as many periods as needed). The engine does not always consume 480
frames per pass (128- or 144-frame periods in low latency, a 44.1 kHz mix, 512-frame or 20 ms
periods on USB and Bluetooth, late wake-ups that merge two events): writing one 10 ms frame per
event starved it in pieces and the sound was robotic.

**When each frame plays**: with the device position (`IAudioClock::GetPosition`, converted with
`GetFrequency`), what was written and not yet played is "frames written − position", which includes
the buffer and the engine latency to the device. If the client has no clock, the buffer padding
(`GetCurrentPadding`) plus the stream latency the engine reports (`IAudioClient::GetStreamLatency`);
never a constant. **When it was captured**: the QPC stamp of each packet (`GetBuffer`), moved to the
local clock with one reading of the device clock (`GetPosition` also returns the QPC of the moment
it is called); without it, the arrival.

In loopback WASAPI gives no events while nothing plays: the ring delivers silence if no audio
arrives within 40 ms (`platform::ring`).

| Item | Value / behaviour |
|---|---|
| `OPEN_TIMEOUT` | 5 s: the longest the thread may take to open the device |
| `CAPTURE_BUFFER_HNS` | 500 000 (50 ms): shared buffer requested to capture. It adds no latency: each event reads every packet there is, so it is only the margin for a late wake-up. With 10 ms (the engine period), any thread delay lost audio (`AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY`) |
| `RENDER_BUFFER_HNS` | 500 000 (50 ms): buffer requested to play: the target level must fit with 20 ms periods. It adds no latency: it is filled only up to the target |

## wasapi::endpoint

- `Endpoint`: what to open. `ProcessTree(pid)`: loopback of a process and all its descendants;
  Windows cannot capture a process without its children: `new_application_loopback_client(pid,
  false)` is not "without the tree" but "the whole system except that tree"
  (`PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE`). `AllButSelf`: everything that plays except
  coroom (this process and its children), so the room voices do not come back as game audio;
  Windows 10 20348+, before that the whole default output (with a warning). `Capture(name)`: a
  microphone. `Render(name)`: playback.
- `backend(err)`: `Backend("WASAPI: …")`.

## wasapi::clock

- `DeviceClock { clock, frequency }`: `IAudioClock` with its position units per second
  (`GetFrequency`). `read()`: position in 48 kHz frames, the QPC (100 ns units) at which it was
  read, and the local instant of the reading (the middle of the call).
- `stream_latency(client)`: the stream latency the engine reports (`GetStreamLatency`), if any.
- `qpc_to_instant(qpc, reference)`: local instant of a QPC stamp in 100 ns units, with
  `reference` = (QPC, instant) of a device clock reading.
- `capture_gap(expected, index, discontinuity)`: frames lost before a capture packet: with
  `AUDCLNT_BUFFERFLAGS_DATA_DISCONTINUITY`, how far its device position (`index`, frames since the
  stream started) jumps from where the previous ended (`expected`). None without the flag, without
  a previous packet or without a forward jump.
- `duration_frames(duration)` / `frames_duration(frames)`: 48 kHz conversions.

## wasapi::open, wasapi::shared

`open` holds `Opened` and `open`; `shared` holds `open_shared`, `low_latency`, `mix_device_format`
and `render_pacing`.


- `Opened { client, handle, io, prefilled, device, follows }`: the initialised and started client,
  its event, the capture or render client (with its pacing), the silent frames written before
  starting, the device frame format (ours, or the mix format if that gave low latency) and, when
  it opened the default device, its flow and id (the stream follows that default).
- `open(endpoint, format)`: opens the stream. Loopback goes in classic mode. For playback, one
  period of silence is written before starting: the engine's first pass has something to read and
  the first event already fills up to the target.
- `open_shared(device, wave, format, direction, classic)`: low latency with our format, then with
  the mix format (we convert), then classic. Each attempt starts from a fresh `IAudioClient`: one
  whose `Initialize` failed is never reused. Returns the client, the device frame format and the
  engine period in frames when low latency worked.
- `low_latency(device, wave)`: initialises with the engine minimum period and, if another process
  has locked the engine period (`AUDCLNT_E_ENGINE_PERIODICITY_LOCKED`: a browser or voice client
  already in low latency), with the current period, still below the classic 10 ms.
- `mix_device_format(mix)`: the engine mix format as a device format, if we can convert it: 48 kHz
  with 32-bit float or 16/32-bit integer samples.
- `render_pacing(client, engine_period, device)`: buffer and period of an initialised playback
  stream in 48 kHz frames (device frames match ours: the mix format is only used at 48 kHz, and
  with automatic conversion buffer and padding count in our format). Without a low-latency period,
  the `GetDevicePeriod` one.
