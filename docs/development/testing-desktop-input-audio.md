# Desktop tests: input, audio and idle inhibition

What the `coroom` (apps/desktop) test binaries `input`, `audio` and `inhibit` check, why their
thresholds are what they are, and how `inhibit.rs` keeps the screen awake.

## Common setup (`input`, `audio`)

- End to end in process: a real server (`coroom-server`, ephemeral ports), a host with a synthetic
  video source, guests without a window, everything on `127.0.0.1` and encrypted with SFrame.
- With `cargo test` the tests of one binary run one at a time (a shared lock, `serial()`) so they
  do not steal CPU from each other. With nextest each test is its own process and the `realtime`
  group in `.config/nextest.toml` allows two at a time.
- Functional behaviour (what arrives, in which order, permissions) uses `assert!`. Wall-clock
  dependent counts and latencies use `coroom_testkit::timing_assert!`: they warn without failing.
- What used to be awaited with a fixed sleep is awaited by polling what was recorded or measured,
  with a generous deadline.

## `input` (tests/input/)

The host uses a `RecordingSink` instead of the platform sink; guests replay input scripts
(`play_script`). Small video (320x180 at 30 fps): input is what is measured.

| Test | Checks |
|---|---|
| `permission::a_*` | Without permission nothing reaches the sink and every event is counted as dropped; the guest learns its drops through the `InputReport`. |
| `mouse::b_*` | With keyboard and mouse, 3 000 `MouseMove` at 1000 Hz all arrive, in order (the input gate); keys typed before, during (another thread) and after the moves arrive in order. |
| `slot::c_*` | Gamepad slot 2: buttons and axes arrive with `slot = 2`; another guest cannot be given that slot (nor slot 9) and its events on slot 2 are dropped. |
| `release::d_*` | Pause: the sink receives `ReleaseAll` and nothing else until resumed. |
| `release::e_*` | Kick: `ReleaseAll`, the slot is released and is free again for a new guest. |
| `latency::f_*` | Input latency (`received - sent` on the session clock) p95 < 5 ms on localhost. |
| `latency::g_*` | Through the relay: several guests share one host connection; each guest's input is identified by its pairwise key and arrives just as complete. |
| `raw_pad::h_*` | A raw (pass-through) gamepad follows the host's choice: raw, converted back to the Xbox 360 one, and refused raw when its descriptor also declares a keyboard without keyboard permission. |
| `vibration::i_*` | Output reports written by the host driver to raw gamepads reach only the guest of that slot, unchanged, in order, with the report number first. |
| `rumble::i_*` | Rumble of converted gamepads reaches only the guest of its slot; the latest state wins, the stop arrives, and losing the slot clears it. |
| `video_off::j_*` | With the video off the guest's input is released and dropped, but its gamepad stays plugged in its slot until the video is back on. |

Notes:

- The sender merges relative `MouseMove`s when the pending packet fills (64 events: a stall of more
  than 64 ms of the 1000 Hz thread) and always merges `GamepadAxis` events of the same axis. Total
  displacement is preserved but the exact event count depends on load. Functional checks are the
  sum of displacements and the order of keys and buttons; exact counts and latency are
  `timing_assert!`.
- Numbered moves (`dx` = 1, 2, 3, ...) are checked in order even if some were merged (only with the
  last pending one): after each received move, the running sum of `dx` is triangular,
  n(n+1)/2 with increasing n, and `-sum(dy)` counts how many moves it contains.
- (a) Every event sent is dropped; those the sender merged into another during a stall are not
  sent on their own, so `dropped + merged == 203`.
- (b) The script runs against the clock: it cannot finish before 3 000 events at 1000 Hz
  (>= 2.9 s). At most one datagram per millisecond (<= 1 040/s), nothing over the stream. Counters
  are published every 100 ms, so the test waits until everything that reached the sink is counted.
- (c) Axes of the same axis merge in the sender when they share a packet: the test waits for the 20
  buttons and the last axis value, not for an event count.
- (f) The session clock needs a few `Ping`/`Pong` (one per second) for its offset, so the test waits
  for an RTT and 1.5 s more. One latency sample per packet and a packet can carry several events:
  1 050 events give about 950 samples on Linux and fewer on Windows (coarser timers); 300 are
  enough for a p95. The guest receives the same measure for its overlay.
- (h) The permission can reach the host before the new gamepad declaration (different paths) and
  briefly enable the previous gamepad; what counts is where it ends up.
- (i, vibration) Negative check without a fixed wait: both outputs are collected from the sink in
  the same batch or consecutive ones, so anything for slot 2 would have arrived first.
- (i, rumble) Negative check without a fixed wait: the three rumbles leave the sink in the same
  batch and in order on each guest's stream, so slot 3's state would already be at the first guest.
- Test HID gamepad descriptor: 8 buttons and two axes, report 1; the keyboard variant appends a
  boot keyboard (report 2) to the same descriptor.

## `audio` (tests/audio/)

Host with synthetic video (640x360 at 30 fps, OpenH264), synthetic audio sources (tones with exact
marks) and sinks that record.

| Test | Checks |
|---|---|
| `game::a_*` | Game audio: 440 Hz tone at the host; the guest records 5 s with no gap longer than one frame and A/V offset p95 < 40 ms against the synthetic video. |
| `voice::b_*` | Voice: a permitted guest speaks (660 Hz) and the host and second guest hear it; the second also hears the host (550 Hz) in the mix. Without permission nothing arrives and nothing is forwarded, but the speaker still hears the room (the permission is for speaking). Nobody hears themselves. |
| `loss::c_*` | Through a `UdpLossy` proxy (2 %, 10 +/- 5 ms): no gap longer than 60 ms (6 frames of 10 ms); losses concealed (PLC) and recovered (in-band FEC or DRED) are counted. |
| `mouth_to_ear::d_*` | Voice mouth to ear (guest synthetic mic -> host synthetic output) p95 < 80 ms, printing the per-stage breakdown of both ends. |
| `relay::e_*` | Through the relay: (a) and (b) the same. |
| `devices::f_*` | With the room open, the host switches microphone (another tone) and halves its voice gain, and the guest switches output; nobody reconnects and sound keeps arriving. |

Measurement notes:

- Video is presented on a synthetic 60 Hz display (`VsyncSink`: `present` returns at the next
  vsync, like a FIFO presenter). With the instant presentation of `NullSink` the 640x360 video takes
  about 9 ms and A/V lands at p50 ~33 ms, p95 36-44 ms depending on load, because the audio sink
  does count device latency.
- A/V and mouth to ear use ledger marks: the sender's capture time converted with the session clock
  and the estimated playback time of the sink, which plays on demand with 10 ms of device latency
  (like PipeWire output with `node.latency = 480/48000`).
- Gaps are measured twice: in the jitter buffer (consecutive frames without a packet) and in the
  recording (10 ms frames below -40 dBFS, while the tone is at -13 dBFS).
- The synthetic microphone has no processing: noise suppression attenuates steady tones.
- `tail` copies only the last seconds of a recording: copying the whole recording often while
  holding the sink lock starves playback on a slow runner.
- `tone_level`: peak amplitude (0-1) of a frequency on channel 0, the median over 100 ms blocks (a
  jitter buffer trim or stretch breaks the tone phase, which is not a failure).
- Each tone arrives at about 0.3 peak; `HEARD` = 0.1, `ABSENT` (background noise) = 0.01.

Thresholds of `check_game_audio` ((a) and (e)):

- 100 frames of 10 ms per second; 80 % is enough (start and end of the session).
- A gap is silence in what is heard: at most one frame. PLC-concealed runs (not silent) can reach
  2-3 frames when the virtual machine stops a thread for 20-50 ms (the capture -> received maximum
  shows it): bounded to 3, scaled by `common::load_factor()`. Both are wall-clock (thread stalls);
  the tone level proves the sound plays.
- Tone present over the whole session (median level > 0.15 means at least half the blocks); still
  playing in the last 2 s only warns, since PLC and jitter buffer trims after a stall lower those
  blocks.
- Capture -> plays latency: from the host capture mark to the time the guest speaker plays it
  (device `played_at`, engine latency included). It is the accumulated frame (10 ms), encode and
  send, the jitter buffer wait (its margin, the jitter p99, plus the phase between arrival and the
  speaker request, 0 to one frame) and device latency. On the reference machine: median 29 ms
  (10.7 + 8.6 + 9.9), p95 39 ms. Bounds: p50 < 40 ms and p95 < 50 ms (one more frame for the phase,
  which drifts between host and guest clocks), both scaled by load because the buffer margin comes
  from measured jitter. The p95 is skipped when the speaker thread stalled (run > 1 frame): the
  queue fills during the stall and the p95 measures how long trimming takes, not the audio path.
- Frames measured: at least one is functional; > 100 depends on the machine (a slow CI loses runs).
- A/V p95: 40 ms on the reference machine times the load factor; 60 ms on Windows, where the CI
  virtual machine scheduler delays output by up to one more audio frame (20 ms) even when encoding
  runs at reference speed.

Scenario notes:

- (b) The test waits until what must be heard is heard (median of the last 2 s blocks: at least 1 s
  of tone) and, with permission, until the speaker knows the host is speaking and the host knows
  the guest is. Without permission it also waits until the 2 s measured all come after the
  permission change (the voice left permitted until then). It asserts on the same measurements it
  waited on.
- (c) As in `tests/remote`: the host advertises only the proxy and the guest nothing, so the path is
  guest -> proxy (2 %, 10 +/- 5 ms, both ways) -> host. With 2 % loss there are concealed frames on
  both tracks within seconds and some recovered by in-band FEC or DRED; the test waits for that and
  at least 3 s so gaps and silence are measured over something.
- (d) 300 voice frames (3 s) are enough for the p95.
- (f) Each change is awaited by looking at the recorded tail (wide deadline: on a slow runner the
  jitter buffer takes longer to drain the old sound). The new microphone replaces the old one in
  the voice thread. The automatic gain control adapts to the new microphone for a few seconds, so
  the reference level is taken once it stops moving. At half gain the level must stay in range
  twice in a row (not a transition block between the two levels). The new output plays what comes
  next.

## `inhibit` (src/inhibit.rs, tests/inhibit.rs)

Keeps the desktop from locking or blanking the screen while a stream is watched or shared. A viewer
playing with a gamepad (which the system does not count as activity) never touches the local
keyboard or mouse, so the session would lock after a while; the host has the same problem when the
guest plays with a gamepad, and a locked host session would capture the lock screen.

- `IdleInhibitor::start(reason)`: inhibits idle locking while the value lives; `reason` is what the
  desktop shows if it asks. A dedicated thread (`coroom-inhibit`) holds the inhibition; failing to
  spawn it only logs a warning.
- `Drop`: dropping the sender wakes the thread, which removes the inhibition. The thread is not
  joined: it is dropped from the UI thread and the portal can be slow to answer.
- Linux: the `Inhibit` portal with the `Idle` flag (GNOME, KDE and others honour it, also inside
  Flatpak). The inhibition lasts as long as the portal request. `PORTAL_TIMEOUT` = 5 s for the
  portal to answer, both when inhibiting and when closing. Waiting for the drop runs in
  `spawn_blocking` so the portal connection keeps being served. If closing times out, the
  inhibition still ends when the portal connection is dropped.
- Windows: `SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED)` on
  the dedicated thread, valid until that thread clears it with `ES_CONTINUOUS`.
- Other platforms: the thread just waits for the drop.
- Manual check with the real desktop: `cargo test -p coroom --test inhibit -- --ignored
  --nocapture` (`INHIBIT_SECS` sets how long it holds, 6 s by default).

### unsafe: hold (Windows)

Both `SetThreadExecutionState` calls only change the execution state of the calling thread, with
system constant flags; the final `ES_CONTINUOUS` only removes what this thread requested.
