# coroom-session: remote::host::attach, remote::host::members, remote::host::chat, remote::host::connect, remote::host::probe, remote::host::control, remote::host::codec, remote::host::encoder, remote::host::keyframe, remote::host::cursor, remote::host::rate, remote::host::room, remote::host::room_signal, remote::host::room_join, remote::host::room_leave, remote::host::commands

## remote::host::attach
- `HostCtx::after_attach`: after a guest connects: current target bitrate, input permissions (to the
  `inject` thread and to the guest, which needs them to capture), stream size, `Sharing`, `AudioConfig`
  of each track, voice permission, who is already talking (the host may have been talking for a while),
  chat history (re-encrypted with the current epoch, its own), the `MoveToRoom` if the room is being
  handed over, `GuestConnected` event, `Members` to all. If within `CAPABILITIES_TIMEOUT` it does not
  say what it decodes, H.264 software is used ("guest N did not say what it decodes within S s; using
  H.264"). The keyframe for it is not requested here: its decoder is not open until its capabilities
  arrive and it gets `CodecSelected`; `renegotiate` requests it.
- `HostCtx::detach(guest, sender)`: removes the guest's link (only if it is `sender`'s), clears path,
  RTT, target; each connection starts with video on (on reconnect the guest repeats it) and without a
  declared gamepad; forgets its caps, stops its voice state, releases its input and frees its slot.
- `attach(ctx, guest, connection, control)`: serves the guest over its connection (direct or relayed):
  creates the sender with the session clock origin (relayed links capped by the relay limit), input and
  voice readers, control datagrams task, installs the pending epoch, registers the link `On`, runs
  `after_attach`, link probe and control reader.

## remote::host::members
- `broadcast_members()`: `Members` to every guest (who is in the room, so each can mute whoever). The host
  goes without name or avatar (guests already have them from signalling). At most `MEMBERS_MAX`, names
  truncated to `MEMBER_NAME_MAX`.
- `send_to_guest(guest, message)`: a control message only for `guest`.
- `send_permissions(guest)`: current input and voice permissions to `guest`; without voice, it stops
  talking.
- `voice_state(guest, speaking)`: `guest` starts or stops talking: recorded and the other guests are told.

## remote::host::chat
- `chat_line(entry, own)`: the UI line from a history entry.
- `chat_from_host(text)`: what the host writes (already validated and counted in `send_chat`); the local
  event is emitted with the chat locked, like the broadcast, so its order is the history's. Error:
  "could not send the chat message: …".
- `chat_from_guest(guest, sealed)`: opened, validated (leaf, text and rate), given author and time,
  stored and broadcast to all (author included). Broadcasts happen with the chat locked so they leave in
  counter order. Rejections emit `ChatRejected` ("the one from NAME (guest N): reason").
- `chat_clear()`: clear for everyone ("could not clear the chat: …").
- `send_chat_history(guest, control)`: the history to a guest that just connected.

## remote::host::connect
`connect_guest(ctx, guest, key, addrs, extra)`: connects to the guest directly or, if not possible,
through the relay. The relayed connection is opened at the same time as hole punching (if the room is
bound to the relay) and set aside: when punching fails it is already ready and does not add its round
trips to the 3 s of punching. Candidates the guest announces later (the WAN its router opens) come in via
`extra`. With `force_relay` no direct addresses are tried (reason "relay use was requested"). Emits
`Candidates`. Warnings: "guest N cannot connect directly and the room has no relay", "guest N cannot
connect either directly or through the relay". A duplicate connection or a non-member is closed
("duplicate connection"). The control stream must be accepted within `REPLY_TIMEOUT` and its hello must
carry the guest's identity key ("the control stream is not the guest's", "the guest did not open the
control stream in time"; closed with reason "control").

## remote::host::probe
- `probe_link(ctx, guest, sender)`: link probe towards a just-connected guest and, while it lasts, the
  periodic ones. On connect, before the guest asks for video, a ladder of trains
  (`startup_probe_paces`, up to several times the maximum: dispersion only measures bottlenecks below
  the send pace, and pacing needs to know the headroom). Its report starts its rate control
  (`MediaSender::on_probe_result`: the target and, if a train lost against a limiter, the burst ceiling)
  and sets the pacing rate. Then every `PROBE_POLL` it checks whether some receiver's rate control asks
  for a probe (`MediaSender::probe_due`: raise the ceiling when it throttles) and sends a short one
  (`CHECK_PROBE_PACKETS`). With video off no probe leaves: the probe is for video.
- `watch_relay(ctx, state)`: warns if the relay drops the room's binding (quota exhausted, room closed)
  and it could not be rebuilt ("the relay stopped forwarding the room (code)"): guests that were on it
  reconnect directly if they can.

## remote::host::control
- `control_datagrams(ctx, guest, connection, sender)`: serves datagram copies of `Nack`,
  `KeyframeRequest` and `Feedback` from a connection: they arrive before the control-stream ones when the
  stream lost a packet. Repeats resend or apply nothing (`MediaSender::on_nack`, `KeyframeGate`,
  `MediaSender::on_feedback`). Video requests while paused are ignored.
- `video_request_while_paused`: if a message asks for video (a video `Nack` or a `KeyframeRequest`) and
  the guest does not receive it (paused or just resumed): no repair and no keyframe for it (what was in
  flight when pausing; on resume its keyframe is requested by `resume_video`).
- `control_reader(ctx, guest, receiver, sender, reply)`: reads a guest's control: `Feedback`, `Nack` and
  `Ping` are handled by the sender; `KeyframeRequest` asks for a keyframe; `Capabilities` stores them
  (warning if below what is sent), sets `can_host` and renegotiates; `VoiceState` only counts with voice
  permission; `ProbeResult` (already applied by the sender) records the best measured rate and emits
  `LinkProbe` when it changes; `Chat`; `VideoPaused`; `HandoffReply` (a code that is not a room code
  counts as "no"); `Bye` ends. On end: `detach`, connection closed ("end").

## remote::host::codec
- `renegotiate(ctx, guest)`: chooses the codec with what the connected guests that already said it
  decode, and its format (`choose_format`); if anything changes, opens the new encoder (off the runtime:
  opening a GPU encoder takes time), hands it to the `encode` thread and announces it to all with
  `CodecSelected`. If nothing changes, only `guest` (the one that just arrived) is told. If the chosen
  codec does not open in that format, the default format (4:2:0 SDR) is tried, then the other common
  codecs. Only guests watching the video count: a paused one decodes nothing. Warning when none fits:
  "there is no codec that the host encodes and every guest decodes"; why the video is not in the
  requested format (4:4:4, HDR) is warned once per reason; "could not open the CODEC encoder in FORMAT:
  …".
- `negotiate(ctx, guest, resumed)`: with `resumed`, `guest` just turned its video on: if the codec stays
  and it already has its `CodecSelected` (sent to everyone, paused ones included), it only needs the
  keyframe (`resume_video`); announcing again would make it reopen the decoder needlessly. When the codec
  stays and the guest is new (not resumed), a keyframe is requested (it just opened, or will open, its
  decoder; with a still screen the `encode` thread repeats the last frame). A new encoder starts with a
  keyframe, so no extra request is needed for those resuming.
- `watching_caps`: capabilities of watching guests with their names (fallback "guest N").

## remote::host::encoder
`open_encoder(ctx, calibrate, codec, format, video, encoders) -> Result<Backend, String>`: with several
backends for the codec (automatic mode), the one with the lowest measured latency
(`EncoderSet::open_calibrated`: a few tenths of a second the first time, off the runtime); with one
(explicit setting), that one. It only measures with no encoder running (at room open, before the first
guest): with the screen already on air, opening and measuring several GPU encoders would stutter it, so
then what was already calibrated on this GPU is opened without measuring (`open_remembered`; with nothing
stored, the preference list). Capture delivers what the preferred encoder imports (at room open); if the
opened one cannot read those images (NVENC with DMA-BUF, software with D3D11), capture moves to CPU
memory before the first frame. What is decided while encoding (import or download) is requested by the
`encode` thread. Emits `VideoCodec { codec, detail }` with detail `encodes LABEL[ · FORMAT]` (format only
named when not the default 4:2:0 SDR) and nothing else: the calibration (`calibrated: p95 X ms` or
`freshly calibrated: …`) and the rate control go to the log (`video encoder open`), not to the screen.
The desktop app strips the `encodes` prefix.

## remote::host::keyframe
- `keyframe_request(ctx, group, rtt)`: serves a guest's `KeyframeRequest` through the `KeyframeGate`.
- `keyframe_decision`: carries out the gate's decision: a keyframe now, a deferred one (counted as
  coalesced) or none (counted as coalesced).
- `resume_video(ctx, codec, format, keyframe)`: with `codec`/`format` decided (under `HostCtx::current`):
  guests that turned video on (`Resuming`) and already have that `CodecSelected` move to
  `AwaitingKeyframe`. With `keyframe`, that keyframe is requested at the `KeyframeGate` pace (max RTT of
  those resuming): toggling quickly does not force keyframe after keyframe on others. One without
  capabilities yet keeps waiting: the negotiation that brings them admits it.
- `announce(ctx, codec, format, guest)`: `CodecSelected` to `guest` or, with `None`, to everyone
  connected, paused ones included (on resume they already know what to decode); records it per link.

## remote::host::cursor
`cursor_loop(ctx)`: sends the cursor to each guest at most every `CURSOR_PERIOD` and only when it
changes: each position in a numbered control datagram per connection (last wins; a loss does not hold
back the next) and a copy on the control stream at most every `CURSOR_STREAM_PERIOD` (the fallback if
datagrams do not pass). Sending every position over the stream froze the cursor ~100 ms (the PTO) on a
loss and then replayed old positions. The shape goes once per shape and per guest over the stream,
before the first position that uses it. `CursorSent` keeps, per guest, the last position and shape sent
over the stream and when.

## remote::host::rate
- `INPUT_REPORT_TICKS = 10`: every how many `rate_loop` periods each guest is told its input latency.
- `send_input_reports`: `InputReport` (latency percentiles clamped to `u32`, applied/dropped/repaired
  counts) to each guest that has sent input, only when its counts changed.
- `rate_loop(ctx)`: every `RATE_PERIOD`: stats line (`coroom::stats` target) while encoding, input
  reports, encoder bitrate = minimum of the watching guests' targets (announced with `TargetBitrate` when
  it changes), and each guest's path, remote, RTT and target.

## remote::host::room
- `Member { key, leaf }`: a room member.
- `Room`: the host's room (only the main task touches it): MLS group, code, advertised candidates,
  members, `connecting` (guests with hole punching in progress and the channel of their late
  candidates), `moved` (handing over the room via `Command::MoveToRoom`: whom to notify when nobody is
  left).
- `mls(to, payload)`, `send_candidates(guest)`.
- `announce_mapping(report, observed)`: the router answered: if it opened the port, the WAN address is
  added to the candidates and they are re-announced to every guest (those in hole punching try it
  immediately).
- `on_mls(guest, payload)`: accepts a guest's `PairwiseOffer` (post-quantum offer required,
  `pairwise_info(code)`), installs its input key and emits `InputKeyReady`; errors are warnings ("could
  not prepare the input key of guest N", "the input key offer of guest N is not valid").
- `install_chat_key(forget_older)`: installs the chat key of the group's current epoch.
- `move_all(message, done)`: the room moves to another: the notice to everyone connected and, from now
  on, to each one that connects (`after_attach`); `done` is signalled when nobody is left
  (`check_moved`: everybody left on receiving the notice).
- `shutdown()`: `Bye` to all, 50 ms, close the endpoint.

## remote::host::room_signal
`Room::on_signal`: handles signalling: `PeerJoined` (→ `on_peer_joined`), social events forwarded as
session events (`Invited`, `JoinRequested`, `JoinDeclined`, `FriendRequested`, `Activity`, `OwnRooms`,
`Presence`), `Avatar` (a guest changed theirs: its status and everyone's `Members` carry it),
`QuotaExceeded`/`RelayDisabled` (relay unavailable), `Candidates` (starts `connect_guest` once per guest;
a second announcement, the WAN its router opened, goes to the running attempt if any), `Mls`,
`PeerLeft`, `Error` (`PeerNotFound` is harmless: a message to a guest that already left; others warn
"the server says: …").

## remote::host::room_join
`Room::on_peer_joined(guest, identity_pk, key_package, peer)`: the same account from another device is
named "Name (Device)". Rejects (kick) a guest with the host's own identity ("same --data-dir?") or whose
KeyPackage cannot be added. If the identity claimed by the server is not the one of the signed MLS
credential, the guest is removed again (new epoch and chat key, older chat keys forgotten) and kicked.
The guest is admitted on the endpoint before receiving the candidates (see the guest side: a handshake
rejected after the client accepted it would break hole punching). Then: Commit to existing members,
Welcome and signed X-Wing key (`HostPqKey`) to the newcomer, candidates. The new epoch's chat key is used
immediately (whoever has not processed the commit yet buffers until they have it); older ones are kept
(nobody left). The new media epoch is installed when the guest connects (`pending`). Registers the
`GuestStatus` (permissions `Permissions::on_entry(guests_muted)`, safety number, fingerprint) and emits
`GuestJoined`. Errors: "the commit did not add the guest", "the Welcome is missing".

## remote::host::room_leave
`Room::remove(guest, kicked)`: takes a guest out: new epoch at once, commit to everyone (also to the
kicked one, so it knows it is out), chat keys rotated forgetting older ones (the one leaving knew them),
`Kick` signal if kicked, `Bye` and close of its link ("kicked" / "left the room"), identity revoked on
the endpoint, input released and slot freed before forgetting it, voice stopped, its chat messages stay
in history but its rate limit is forgotten, `Members` rebroadcast, `GuestLeft` emitted. Failure to
remove from the group is a warning.

## remote::host::commands
`Room::on_command(command)`: returns `Some(result)` to end the main loop. Handles `Kick`,
`PermissionsChanged`, gamepad mode/status/output/rumble to a guest, `Video`, `Chat`, `ChatClear`,
`OfferHandoff` (a device that cannot host is a "no" without asking), `CancelHandoff`, `MoveToRoom`,
`Reconnect` (no-op for the host), `Invite`, `DeclineJoin`, `Close` / channel closed (ends `Ok`).
