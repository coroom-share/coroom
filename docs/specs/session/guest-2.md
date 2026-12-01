# coroom-session: remote::guest::room, remote::guest::receive, remote::guest::control, remote::guest::cursor, remote::guest::watch, remote::guest::media

## remote::guest::room
`Room`: guest room state, touched only by the main task: signaling sender, server address (the
relay listens on that same UDP socket), host key, KeyPackage bundle until the Welcome, MLS group,
relay binding (while alive the host is reachable at `virtual_addr(HOST_PEER_ID)`), whether relay
availability is known (`RelayToken`, or `QuotaExceeded`/`RelayDisabled`), host candidates,
connection task, channel for candidates arriving while connecting (the host's WAN), frame queue,
decode control and the disconnection channel.
- `on_signal`: MLS from the host; host candidates (a second announcement goes to the running
  connector); relay token -> bind (failure means no relay); quota/disabled -> no relay; social
  events re-emitted (`Invited`, `JoinRequested`, `JoinDeclined`, `FriendRequested`, `Activity`,
  `OwnRooms`, `Presence`, `Avatar`; the host's avatar is kept for later `Members`); `Error`:
  `Kicked` -> `Removed`, `RoomClosed` -> `RoomClosed`, others warn "the server says: …".

### remote::guest::room::mls
- `on_mls`: `Welcome` (once; repeats ignored) joins the group, verifies the group's host leaf key
  is the room host's identity ("the MLS group was not created by the host's identity"), stores own
  and host leaves, installs media keys and a fresh chat key forgetting older ones (also on rejoin).
  `Commit` (ignored before the Welcome) installs the new epoch's media keys and chat key,
  forgetting older chat keys if someone left; `Removed` marks the guest out of the group (no new
  keys, nothing more presented) and ends with `Removed`; a rejected commit warns.
  `HostPqKey` starts the pairwise secret.
- `start_pairwise`: HPKE pairwise secret with the host's signed X-Wing key. **No X25519 fallback**:
  the host always publishes its signed X-Wing key, so a key that does not verify is tampering on
  the way (the server forwards it) and falling back would downgrade post-quantum protection
  (`docs/development/security.md`, finding C-1). Input stays disabled and a warning is shown. On success sends
  `PairwiseOffer`, stores the secret for `HOST_PEER_ID` and emits `InputKeyReady`.

### remote::guest::room::connect
- `no_relay(problem)`: the room has no relay, direct only; emits `RelayUnavailable(problem)`.
- `maybe_connect`: connects once host candidates are known and relay availability is known.
  Without host candidates (host forces relay) the direct path is not tried, unless there is no
  relay. Spawns `receive` and reports its result on the disconnection channel.

## remote::guest::receive
- `Dial`: host key, candidates, relay address, force relay, punch timeout, quality probe window.
- `receive`: after `establish`, starts the audio reader if there is a player, sets `Active`, emits
  `Connected`, `Candidates`, `Reconnected` (if reconnecting), spawns `control_loop`, and sends the
  capabilities immediately: the host does not open its encoder nor send the first intra until it
  has them (a one-second `Ping` wait here used to add to time-to-first-frame). The quality
  estimate runs in the background meanwhile; `Feedback` arrival marks wait until the clock has
  samples (`Clock::remote_us_i32`) so rate control never takes a half-estimated offset. Then
  control datagrams, playing on, input stream (encrypted with the pairwise secret), `media_loop`,
  and teardown (`Bye`, close "end").

### remote::guest::receive::establish
Connects (direct or relay), opens the control stream with `Hello` (guest role) within
`REPLY_TIMEOUT`, checks the peer is the room host ("the control stream is not from the room's
host", close "identity"), creates the `MediaReceiver` and publishes path, connection, receiver
and control in the link. With video off (before reconnecting or while connecting) the new
connection starts with video on at the host: `VideoPaused { paused: true }` is repeated before
the capabilities so the host does not count this guest when negotiating; done under the link lock
like `RemoteSession::set_video_paused`, so one at a time never leaves the host with stale state.

### remote::guest::receive::quality
- `spawn`: measures RTT, emits `QualityEstimate` and the `LinkProbe` from the probe the host sent
  on connect.
- `measure_rtt(window)`: a `Ping` every `QUALITY_PING_PERIOD` and the median of their `Pong`s
  (handled by `control_loop`); without `Pong`, QUIC's RTT.

## remote::guest::control
`control_loop`: host control messages: clock, timing marks, target bitrate, codec, cursor, cursor
shape, audio config (logged), voice permission, handoff offer/cancel, `MoveToRoom` (only valid
room codes), sharing, voice state, members, chat, input-related (delegated), `Bye`. A `Cursor` on
the stream is applied only if cursor datagrams are not fresh: after a loss the stream delivers
stale positions at once; it goes with the next frame and, if the window composes the cursor
between frames, is applied immediately.

### remote::guest::control::codec
- `select_codec(core, decode, codec, format, restart)` (crate): applies a `CodecSelected`. With
  `restart` (same `CodecSelected` again: the host reopened its encoder) the decoder is reopened;
  otherwise the new one is requested and `VideoCodec` is emitted with detail "decoded by {label}"
  (plus " · {format}" if not default) or "no decoder for this codec in {format}".
- `CodecState::on_selected`: sets reassembly deadlines from the real fps (bounded by the
  receiver); the first `CodecSelected` on a connection never reopens even if equal to the one
  before reconnecting. With video off the host chooses without counting this guest (maybe
  something it cannot decode): the choice is held in `held_codec` and applied when video turns on.

### remote::guest::control::input
Input permissions, host frame size, `InputReport` (p99/max approximated by p95; also stored in the
latency ledger), gamepad mode/status/output/rumble.

### remote::guest::control::members
`Members` within limits mapped to `RoomMember`; the host entry (guest 0, empty name) comes without
name or avatar: those come from signaling. `you` = own leaf.

### remote::guest::control::timings
`Timings`: host stage marks (captured, encoded, encrypted, sent) waiting until the clock offset is
known (first `Pong`), bounded by `MAX_PENDING_TIMINGS`; then placed in the local clock in the
latency ledger, giving all eight stages per frame.

## remote::guest::cursor
- `control_datagrams`: reads datagram copies of host control messages; today only `Cursor`. It
  arrives numbered (the datagram tag) and the newest wins; out-of-order ones are dropped (circular
  arithmetic; the first after a silence always counts). A lost datagram does not hold back the
  next ones as on the stream (where a loss froze the cursor ~100 ms and then replayed old
  positions).
- `cursor_datagrams_fresh(core, now)`: a datagram `Cursor` arrived less than
  `CURSOR_DATAGRAM_FRESH` ago.

## remote::guest::watch
| Item | Meaning |
|---|---|
| `WATCH_PERIOD = 100 ms` | media loop watchdog tick |
| `STALL = 500 ms` | no decoded picture this long while frames arrive: video is stuck |
| `FIRST_FRAME_GRACE = 1 s` | wait for the first frame of a connection before requesting it (the host sends an intra once it gets the capabilities) |
| `RESUME_SCAN = 256` | frames scanned to find the first decoded one after video is turned on (the intra is first; if lost, one of the following) |

- `MediaWatchdog`: path watchdog. If, with the codec chosen, no datagram from the host (any track)
  and no `Pong` to the per-second `Ping`s arrives for `MEDIA_WATCHDOG`, the path is dead (NAT
  forgot the mapping, relay fell) and the guest reconnects without waiting for QUIC's
  `IDLE_TIMEOUT`. `VideoWatch` only requests intras; this reconnects.
- `VideoWatch`: keeps video moving even when nothing arrives: the intra sent on connect may arrive
  before the decoder is open and, with a still screen, no other frame triggers a request (the
  guest used to stay at "Joining the room" with audio and input working). `stalled` requests an
  intra with the codec chosen while nothing was decoded on this connection (as soon as any video
  arrives, or after `FIRST_FRAME_GRACE`), or if frames arrive but none decoded for `STALL`.
- `Resumed`: video turned back on at `at`; frames received since then until one decodes; `decoded`
  logs the time from the request to the first decoded frame.

## remote::guest::media
- `capabilities(decode)`: what the guest announces: what it decodes, minus decoders that already
  failed in this session (see `DecodeControl`), and whether it can become host.
- `media_loop`: receives, decrypts and hands frames to decoding; on its own timer re-announces
  capabilities if the `decode` thread ran out of decoders for a codec, runs the path watchdog
  ("no data from the host for N s" -> network error, reconnect), and requests intras if video does
  not progress. With video off nothing is watched or requested. `recv_frame` is cancel-safe: what
  was received stays in the receiver. The last video group goes in `KeyframeRequest` (the host
  ignores requests older than the intra it just sent). Measures time to first decoded frame after
  turning video on.
- `request_keyframe`: sends a `KeyframeRequest` if someone asked (decoder, drop, decryption or the
  watchdog) and none was sent within `KEYFRAME_REQUEST_PERIOD` or two RTTs (time for the requested
  intra to arrive).

### remote::guest::media::frame
`on_frame`: counts receiver drops, ignores non-video, extends frame ids, skips decoding while video
is off (in-flight frames; the decoder stays open waiting for the intra on resume), marks
`Received`, stops if removed or stopping, decrypts (SFrame: only host leaf and video track; a
decryption failure drops, requests an intra), marks `Decrypted`; a keyframe clears pending
requests (also what the decoder asked for earlier frames, which the intra replaces); records the
received bitrate (the encoded one is measured by the host); hands off with "latest wins"
(an eviction requests an intra).
