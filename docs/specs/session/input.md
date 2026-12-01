# coroom-session: remote::input, remote::input::host, remote::input::readers, remote::input::pad, remote::input::state, remote::input::worker, remote::input::pause

## remote::input

Guest input in the remote session, both sides.

**Host** (`HostInput`): for every guest with a pairwise secret it keeps an `InputCipher` indexed by its
`key_id`. For every connection (each guest's direct one, and the relay's, which carries several guests)
two tasks run: one reads the datagrams of the `Input` track (separated from media datagrams by the
connection itself) and the other accepts the input streams the guest opens (gamepad declarations only).
Both open the seal (which authenticates the guest: without its key nothing opens) and hand what arrives to
the `inject` thread, the only one that touches the `InputSink`. That thread holds the authoritative state
of permissions and pause, so everything happens in order:
- what is not permitted is dropped and counted;
- pause drops everything and releases what is held (`release_all`); the same applies while the host shares
  nothing ("Stop sharing" or a voice-only room);
- removing or changing the gamepad slot destroys or creates the virtual gamepad;
- kicking or losing a guest releases what it holds and frees its slot.

Each packet carries the events plus the guest's full state (`InputState`). With a contiguous sequence the
events are applied in order; on a gap (a lost datagram) the thread compares its view of the guest with the
incoming state and applies the difference (`InputState::diff`): nothing stays stuck pressed or unpressed.
Anything older than the last applied packet is dropped.

Permitted events of a packet go to the sink **batched** per class (keyboard+mouse, or one gamepad) and in
order (`InputSink::inject_batch`): the sink writes them as one frame (uinput, EI) or one call (`SendInput`),
so a stick with X and Y changed reaches the game as one sample.

**Watchdog**: the guest repeats its state every `KEEPALIVE_PRESSED` while it holds something. If nothing
arrives from a guest within `STALE_AFTER` and its view has something pressed (a release, its repeats and the
keepalives were lost, or the link died), what it holds is released without waiting for the QUIC idle timeout,
and the next packet is reconciled against the view even if its sequence is contiguous.

**Per-stage latency**: from `queued_us` of the packet (capture → send on the guest), `received − sent` on the
clock of that guest's `MediaSender` (the one answering its `Ping`s) and the injection time measured here, each
guest gets its capture → injected breakdown in its `GuestStatus`, in the summary and in the `InputReport` sent
back to it. Published every `PUBLISH_PERIOD` (what `rate_loop` takes to read them), not per packet: sorting
samples is not part of the injection stage.

**Guest** (`GuestInput`): with the connection open and its pairwise secret, it opens the input stream
(preamble with its `key_id`), creates the `InputSender` and leaves it ready for the window or the script.
It receives `InputPermissions`, `HostFrameSize` and `InputReport` over the control channel.

Constants:

| name | value | meaning |
|---|---|---|
| `KEY_WAIT` (pub) | 5 s | how long the host waits for the key of an input stream (the HPKE offer travels via signalling and may arrive after the connection); also the guest's wait for its key |
| `LATENCY_WINDOW` | 2048 | latency samples kept per guest and stage |
| `MAX_NEGATIVE_US` | 2000 µs | a negative clock offset larger than this discards the sample (clock not converged yet) |
| `PUBLISH_PERIOD` | 100 ms | how often `inject` publishes latency and counters to `GuestStatus`; equals `RATE_PERIOD` of `rate_loop`. Slot, permissions and gamepad mode are published immediately |
| `OUTPUTS_PERIOD` | 5 ms | with gamepads assigned, how often output reports (rumble, LEDs) and motor state are collected from the sink for the guest (on Linux, also the longest a game uploading a rumble effect to the uinput gamepad waits) |

- `eis_provider(share: RemoteDesktopShare) -> EisProvider` (pub): the capture's EI socket as the injection
  provider; the capture opens the `RemoteDesktop` session after its own and says what is being streamed. Waits
  up to 300 s for the socket.
- `pointer_area`: maps `coroom_capture::SharedArea` to `PointerArea` one to one.
- `normalized(value, side) -> u16`: a pixel coordinate in a frame of `side` pixels as `0..=65535`; values
  outside the frame (cursor on another monitor) clamp to the edge.
- Re-exports: `GuestInput`, `PadReport` (pub); `HostInput`, `Job`, `open_guest_input` (crate).

## remote::input::host

- `Job` (crate): work for the `inject` thread.
  - `Packet { guest, seq, received, queued_us, network_us, events, edge_seq, state, pads }`: a packet of an
    already authenticated guest. `received` = datagram arrival; `queued_us` = capture → send on the guest;
    `network_us` = capture → received with synced clocks, if known; `edge_seq` = `InputPacket::edge_seq`.
  - `Declare { guest, pads }`: passthrough gamepad declarations from a guest (via the stream).
  - `Permissions { guest, permissions }`: new permissions.
  - `Paused(bool)`: global pause.
  - `VideoPaused { guest, paused }`: the guest turned its video off (or back on). While off its input is not
    applied (like pause, only for it) and its gamepad stays in its slot, at rest.
  - `Eis(EisProvider)`: new EIS connection from the capture (source change with the room open, Linux).
  - `GuestGone(GuestId)`: the guest left, was kicked or lost the connection.
- `HostInput` (crate): host input: keys per guest, readers and the `inject` thread. `rejected` counts
  datagrams or frames that do not open (other key, tampered or replayed).
  - `start(core, sink)`: spawns the `inject` thread with `sink`. Error: `SessionError::Media("could not create
    the inject thread: …")`.
  - `job(job)`: queues a job (ignored if the thread ended).
  - `add_guest(guest, secret)`: installs the guest's input key (`InputCipher::from_pairwise`, role host),
    replacing any previous key of that guest. Error: the cipher error text.
  - `remove_guest(guest)`: forgets its key and releases what it holds (`Job::GuestGone`).
  - `key(key_id)`: guest and cipher for a `key_id`.
  - `spawn_readers(core, conn, only, clock)`: starts the input readers of `conn` (only from `only` if it is a
    guest's direct connection; any guest on the relay connection). `clock` is the media sender of that
    connection, whose clock the guest syncs against.

## remote::input::readers

- `latency_us(clock, received, sent_us)`: `received − sent` in µs of `clock`, truncated to 32 bits like
  `sent_us`; `None` if `sent_us == 0` or the offset is more negative than `MAX_NEGATIVE_US`; clamps at 0.
- `datagram_reader`: parses each input datagram (`parse_datagram`), finds the key, rejects guests other than
  `only`, opens the seal (must be `Channel::Datagram`, packet `seq` must equal the sealed sequence) and queues
  `Job::Packet`. Any failure increments `rejected`.
- `stream_acceptor`: accepts input streams and spawns `stream_reader` per stream.
- `stream_reader`: reads the `STREAM_PREAMBLE_LEN` preamble within `KEY_WAIT`, then waits up to `KEY_WAIT`
  (polling every 20 ms) for the key. If none, warns the host: "input from {guest N | a guest} rejected: it
  did not establish the pairwise key". Then reads chunks (64 KiB), splits frames (`StreamFrames`), opens each
  (must be `Channel::Stream`, message `seq` equals sealed sequence) and queues `Job::Declare`. A malformed
  frame ends the stream; a frame that does not open increments `rejected`.

## remote::input::pad

- `PadState`: the physical gamepad a guest declared for its slot: `slot`, `device`, `active` (the sink has it
  passthrough now), `note` (`PadNote`: why it is not passthrough, if requested), `raw_failures` (consecutive raw reports
  the sink refused).
  - `status()`: what the guest's row shows. The name is written by the guest: one line, no control
    characters or direction marks (`display_text`), bounded; the note is a `PadNote`.
  - `guest_sends_raw()`: whether the guest must send raw reports (active and HID); otherwise converted events.
- `RAW_FAILURES = 20`: consecutive unaccepted raw reports after which the passthrough gamepad is considered
  broken and the converted one returns. One odd report may be a strange size; many in a row mean a gamepad
  the system no longer reads, and the guest only sends raw.
- `NAME_BYTES = MAX_PAD_NAME * 4` (128 chars): max bytes shown of the declared name.
- `guest_reason(reason)`: the reason of a gamepad failure for the guest: only the first sentence (up to the
  first newline or ". "), trailing `:`/`.`/space trimmed, bounded to `PAD_REASON_MAX`; the rest are fix
  instructions for the host's machine, useless to the guest.
- `check_device(device, permissions)`: whether the declared gamepad can be created passthrough with these
  permissions, else the `PadNote` why not. HID: descriptor must parse (the parse error is logged) and
  declare a controller (`NotAGamepad`); if it also declares keyboard or mouse the guest needs
  keyboard+mouse permission (`NeedsKeyboardMouse`). XInput: ok. Converted: `PadNote::of` its reason
  (free text from an older guest is logged and becomes `Unknown`). A sink that refuses to create it gives
  `HostCouldNotCreate` (its error is logged), or the note its `Unsupported` text names.

## remote::input::state

- `Samples`: the last `LATENCY_WINDOW` samples of a stage; `p50()` (0 when empty).
- `GuestState`: a guest's input state in `inject`: permissions; declared `pad`; `pad_problem` (why the virtual
  gamepad of its slot does not exist; while it lasts nothing its gamepad sends goes anywhere: shown in its row
  and told to it); `told` (last `GamepadStatus` sent: slot, state, note); `last_seq` applied; `texts`;
  `view` (what the guest holds/accumulated according to what was applied); counters `applied`, `dropped`,
  `repaired` (sequence gaps reconciled from state); samples `latencies` (capture → injected), `queue`,
  `network`, `inject`; `dirty` (something published immediately changed: permissions, slot, gamepad mode);
  `stats_changed` (new samples/counters since the last periodic publish); `last_packet` (for `STALE_AFTER`);
  `stale` (released due to silence: next packet is reconciled); `video_paused`.
- `PacketTiming`: `seq`, `received`, `queued_us`, `network_us` of a packet.
- `EdgeOrder`: which edges (events that are not continuous) of a guest were already applied: the order number
  of the next. Each packet carries the edges the guest still repeats (oldest first, consecutive numbers from
  `InputPacket::edge_seq`) and new ones after; packets are applied in order (late ones dropped whole), so an
  edge cannot arrive before an earlier one still being repeated: nothing needs buffering.
  - `accept(first, count) -> (done, lost)`: of the `count` edges of a packet (first numbered `first`), how many
    at the start were already applied (the rest are new, in order) and how many were lost for good between the
    last applied and `first` (stopped being repeated before any copy arrived). Wraps in `u16`.

## remote::input::worker

`Worker`: the `inject` thread, sole owner of the sink. Fields: `guests`, `paused` (nothing injected: host pause
or nothing shared), `user_paused` (pause requested by the host), `sharing` (last seen `Shared::sharing`; with
nothing shared guest input does not reach the machine: no keyboard, mouse or gamepads, as in pause), `warned`,
`totals` (applied, dropped), `last_publish`, `last_outputs`, `run` (reused current same-class batch).

- `warn(err)`: warns once per distinct sink error text: `InputDenied` for a refused system permission, else `InputFailed`; the text goes to the log.
- `run(rx)`: loop: calls `sink.tick` (periodic sink work, e.g. key repeat on Windows) and bounds the wait by
  it; the wait is `OUTPUTS_PERIOD` with gamepads (so rumble goes out promptly even if nothing arrives; on Linux
  games uploading effects wait for an answer), else `PUBLISH_PERIOD`. Handles a job plus up to 256 queued ones;
  with continuous input the wait never times out, so `stopping()` is also checked there. Stops on
  stop/end/disconnect. On exit nothing may stay pressed nor any gamepad created: every guest is `gone`, then a
  final periodic publish.
- `housekeeping(now)`: non-job work: follow sharing, silent-guest watchdog, gamepad outputs and rumble (every
  `OUTPUTS_PERIOD`) and stats publishing (every `PUBLISH_PERIOD`).
- `handle(job)`: follows sharing first (a packet arriving after sharing stopped is not injected), then
  dispatches. A packet's `pads` are processed only if the packet was not dropped.
- `command(cmd)`: sends a `Command` to the session loop if present.

## remote::input::pause

- `expire_stale(now)`: releases guests silent for `STALE_AFTER` whose view has something pressed (not in
  pause, not video-paused, once); marks them `stale` so the next packet is reconciled.
- `follow_sharing()`: follows the source: stop sharing ⇒ stop injecting (and release everything); share again
  ⇒ resume.
- `update_paused()`: applies pause = host pause OR not sharing. On entering, releases all guests. On enter or
  leave, passthrough gamepads are removed or come back (a passthrough gamepad has no "at rest" report to
  inject: in pause it is removed — the system releases what it held — and returns on resume). Every guest is
  marked dirty so it is told its input is (no longer) paused.
- `video_paused(guest, paused)`: turning video off releases the guest's keys, buttons and converted gamepad
  (back to rest); the passthrough gamepad stays created with its last report, as when the guest switches to
  another page (it stops sending). Turning it on applies its input again: the view keeps following the guest
  during the pause, so what it pressed meanwhile is not reconstructed.
