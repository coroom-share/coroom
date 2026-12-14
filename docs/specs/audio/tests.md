# coroom-audio: tests

## Unit tests

Unit tests of private items live in a `tests` module file next to each module (`tests.rs`, or a
`tests/` directory when they pass 200 lines). Real-time thresholds use
`coroom_testkit::timing_assert!` next to a functional minimum.

- `platform::ring`: device gaps keep capture times in line (and a huge gap stops at the ring
  capacity); arrivals wake whoever waits for any capture (functional: woken by the arrival within a
  generous deadline, not by the deadline); frames flow through the ring; overruns and underruns are
  counted; capture times come from the device, not the arrival; taking without waiting leaves at
  most one frame behind; on-demand playback splits frames across small and odd quanta in order.
- `platform::convert`: 16-bit is a plain copy; float and wide integers round-trip; channels are
  spread and folded; partial frames are ignored.
- `platform::tuning`: the buffer starts at one burst, grows only on new xruns, never passes the
  capacity and follows the granted size; presentation and capture times from the device stamp;
  the capture backlog is trimmed to two frames; AAudio counts and Android device ids.
- `follow`: a new default of the same flow and the `Console` role moves the stream; another flow,
  another role, the device already in use or no device do not; a lost device reopens; a burst of
  events reopens once after it settles, and an endless one still reopens.
- `pacing`: against a simulated device (each pass consumes `rate` frames, with the fractional part
  accumulated like a 44.1 → 48 kHz conversion, ±1 frame of wobble, and some lost events): a steady
  device settles at one period plus its wobble; a lost event is covered and then measured; the old
  rule of one block per event starves every period but 480; the target respects the buffer and
  unknown periods; an empty buffer counts the real time that passed.
- `codec` (in `tests/codec.rs`): the game profile round-trips with low delay (algorithmic delay measured with noise);
  the voice profile round-trips a tone (SILK is parametric: it does not copy a pure tone's
  waveform, about 8 dB, but reproduces it); bitrates stay in range; PLC, FEC and DRED fill a lost
  frame; 20 ms packets round-trip; short buffers are rejected.
- `jitter`: steady arrivals, reordering and losses, a target that grows with jitter and stays
  bounded, late/duplicate/far packets, silent senders, the A/V extra delay, the queue settling at
  the jitter, bursts after stalls, hiccups, 20 ms packets, arrivals around the tick, slow clock
  drift, arrivals getting later, device stalls, one late packet, priming air for requests off
  the grid, and copies of lost packets (played instead of concealed, never over a packet, not
  counted as arrivals, one packet of extra margin while they come).
- `mix`: a single source passes bit-exact even at full scale; loud sources and gains above one are
  limited without hard clipping; the limiter lets go and the mix is exact again; gains, upmix and
  downmix.
- `sync`: converges with an injected 30 ms offset; stops at what the buffer can do; waits for video
  at most the maximum delay; stays put when in sync; ignores audio without nearby video.
- `processing`: the soft limit; the VAD tells a tone from silence with hysteresis; the processor
  detects voice; what the platform does is not done twice; the backend label.
- `apps`: filters match keys without case; streams group by application; the mix paces itself and
  skips excluded applications; it follows the capture clock instead of inserting silence; two
  captures out of phase mix at one frame per period; the lead capture sets the pace; the filter
  changes while mixing.
- `synthetic`: the tone is continuous and timestamped; a paced tone takes real time; the sink paces,
  records and estimates play times; waiting for room keeps one frame queued.
- `pipewire`: default metadata values, the ALSA wrapper name, `Send` and descriptions, the format
  parameter, unstarted streams. `real_streams_when_a_daemon_is_running`: with a PipeWire server (a
  Linux desktop or CI with `pipewire` running), one second of monitor and playback; without a
  server, it is skipped.
- `wasapi` (Windows only): discontinuities measured by the device position, keys and names from
  the executable, this process has a key, ancestors already captured, coroom never lists itself.

## Integration tests

- `tests/codec.rs` (with `tests/codec/support.rs`): the codec tests listed above, through the
  public API.
- `tests/realtime.rs`: promotion never panics and explains a refusal (CI and containers usually
  have neither RealtimeKit nor an RTPRIO limit).
- `tests/api.rs`: the public root API: sources are `Send` and object-safe (`read_frame`), 10 ms
  frames at 48 kHz, PCM conversions and levels, `GameCapture` display, `game_source(None)` and
  `status()`.
- `tests/latency.rs` (with `tests/latency/`): the audio's own latency, from capture to what is
  heard, with the real pieces of `coroom-audio` and the synthetic devices (no network nor
  encryption): `ToneSource` (real pace, exact stamp of the first sample of each frame) → Opus
  (`Profile::Game`) → `JitterBuffer` → Opus → `Mixer` (game and one silent voice, PLC of the mono
  decoder, as in the room) → `CaptureSink` on demand (a thread acting as device that asks for each
  frame when its 10 ms slot starts and hears it 10 ms of device latency later, like the PipeWire
  output with `node.latency = 480/48000`).
  - It measures, frame by frame, `plays − captured`, split by stages: capture → received (the
    10 ms the frame takes to complete, since the source delivers it with its 480 samples, plus
    encoding), received → decided (the wait in the jitter buffer until the device asks: the jitter
    margin plus the phase between the two clocks, 0 to one frame) and decided → plays (the
    synthetic device latency). The session network (on `127.0.0.1`, tenths of a ms) is measured by
    `apps/desktop/tests/audio.rs` with the whole path.
  - **It measures the pipeline, not the scheduler.** Both threads (capture and device) ask for
    real-time priority, like the real ones, and record how late they woke from each sleep; if one
    woke more than half a frame late (`STALL`, 5 ms) the measurement belongs to the machine
    scheduler (a VM that stops a thread 20 ms queues three frames, which the buffer takes a while
    to trim) and it is repeated, up to `ATTEMPTS` (2) times; if none is clean, it warns and that
    phase checks no times. The first `WARMUP` (150) frames do not count: the margin frame the jitter
    buffer starts with is trimmed when its one-second window passes. Each run captures `FRAMES`
    (250) frames.
  - Budget: the bound is p95 ≤ `BUDGET_MS` (36 ms; measured on the reference machine 30.4, 25.8 and
    29.9 ms for phases 0, 5 and 9 ms, the worst being the 20 ms floor plus encoding plus a whole
    frame of phase); the floor, what cannot be removed (the frame plus the device: 20 ms), checks
    that it really measures. Both depend on the machine and use `timing_assert!`. Functional: the
    tone plays, also in steady state, and nothing plays before its frame was captured whole (the
    20 ms floor does not hold there: the sink dates what plays from its slot time, so a device
    that wakes up to a frame late takes a frame that arrived after its slot started). In steady
    state the jitter buffer neither inserts nor removes anything.
