# coroom-session: remote::host::setup, remote::host::run, remote::host::main_loop, remote::host::stall, remote::host::tests

## remote::host::setup
- `create_room(core, config, endpoint)`: connects signalling within `REPLY_TIMEOUT` ("the server does
  not respond"), sends `CreateRoom` and waits for `RoomCreated` and the relay answer, which comes as
  `RelayToken` or, if the room has none, `QuotaExceeded` or `RelayDisabled`. The relay serves on the same
  UDP socket as signalling: it binds where signalling already reached. Errors: "the server did not create
  the room in time", server `Error` → `Rejected`, "the server closed the signalling", "incomplete room".
- `bind_relay`: bound right away, so a guest that cannot connect directly arrives through the relay
  without waiting; failure emits `RelayUnavailable(RelayProblem::Unusable(…))`.
- `create_group(core)`: creates the MLS group, sets own/host leaf, installs the first epoch's media keys
  and chat key.

## remote::host::run
- `host_main(...)`: runs `run_host` and ends the core with its error.
- `run_host(...)`: binds the UDP endpoint (media congestion control, initial target
  `start_kbps(max)`), starts port mapping, creates the room, binds the relay, fails if `--force-relay`
  was requested and the room has no relay ("the relay was requested (--force-relay) but the room does
  not have it"). Local and reflected candidates are advertised at once; the WAN the router opens is added
  when it answers and re-announced. Builds `HostCtx`; when the stream changes size (another capture, or
  the cap reducing it) guests learn it via `HostFrameSize` as well as from the stream. Emits
  `RoomCreated`, goes `Active`, spawns rate and cursor loops and the relay watcher, runs the main loop,
  then shuts the room down and closes signalling.

## remote::host::main_loop
`main_loop(room, signal, commands, mapping_rx, observed)`: selects over the router mapping report,
signalling events, commands and a 200 ms tick. The tick stops when the shared state is stopping, emits
`SourceLost`, announces sharing changes and warns about a capture stall. After each event,
`check_moved`. Capture stall warning (UI sentence): "The capture has not produced new images for N s.
If the guests see a frozen image while the screen changes, it may be a game in exclusive fullscreen:
switch it to borderless window or share another source."

## remote::host::stall
- `CAPTURE_STALL = 10 s`: time without new captured frames, while sharing, after which the host is
  warned.
- `CaptureStall::check(captured, sharing, now) -> bool`: watches that capture keeps producing frames: a
  window capture that moved to the monitor with a game in exclusive fullscreen had no image and guests
  saw a frozen frame without the host knowing. Warns once per stall; not sharing anything (voice-only
  room) is never a stall.

## remote::host::tests
Private unit tests: relay cap bounds the video with its repair; keyframe requests are coalesced and
spaced (with backoff, reset after a quiet second); resume keyframes are spaced like requests; a stalled
capture warns once per stall; game audio only flows while sharing; a keyframe that never left does not
block later requests; independent losses 300 ms apart each get a keyframe at once (the old rule
deferred the fifth); a loss right after each keyframe still backs off, each wait longer than the last.

## restarting the encoder (`host/restart.rs`)

B3: an encoder that fails while the room runs does not end it. The main loop's tick takes
`EncodeControl::take_failure` and spawns `restart_encoder(ctx, why)`: it logs the reason, emits
`Trouble::EncoderStopped`, forgets the current codec and renegotiates (the same codec reopens, or the
next one if it no longer opens); success clears `EncoderStopped`. `EncoderTrouble` counts failures in
`RESTART_WINDOW` (60 s): more than `RESTARTS_BEFORE_GIVING_UP` (3), or nothing that opens
(`give_up`), is `Trouble::EncoderFailed`, and no more restarts until an encoder opens again (the
user's "Choose automatic" changes the video settings, which reopens): then `encoder_opened` clears
both troubles (`recover` only answers true after a final failure). `fail(now)` → whether it is
final. Tests (`restart/tests.rs`): a few restarts then given up; old failures do not count; giving up
waits for a new choice. `loopback/tests/encode_failure.rs`: a failing encoder is reported once and
the thread waits for a new one.
