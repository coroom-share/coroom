# coroom-session: remote::host, remote::host::gate, remote::host::links, remote::host::start, remote::host::sound, remote::host::voice, remote::host::send, remote::host::ctx, remote::host::video

## remote::host
Host side of the remote session: the room, the MLS group, the connections with the guests, codec
negotiation, encrypted sending, cursor and game audio, the host's own voice and forwarding of the
guests' voice.

- `start(core, config, capturer, encoders, video, sink, host_audio, handle, commands) -> Result<Started, SessionError>`
  (re-exported from `start`): starts the host threads (`inject`, `capture`, `encode`, `send`, and the
  audio threads) and its network task (`run::host_main`). The encoder is not created here: it waits
  until the first guest says what it decodes (see `codec::renegotiate`).
- `truncate_name(name)`: `name` cut to at most `MEMBER_NAME_MAX` bytes without splitting a character.
- `signal_error(err)`: error of the signalling connection; `TransportError::Rejected` becomes
  `SessionError::Rejected` with the server's text, anything else `SessionError::Network`.
- `frame_interval(fps)`: interval between frames at `fps` (at least 1).
- `relay_video_max_kbps(max, cap)`: maximum video rate towards a guest through a relay that limits it to
  `cap` kbit/s (`0` = no limit) given the host maximum `max`: whatever fits with the highest FEC
  (`floor(cap / (1 + MAX_REPAIR_RATIO))`, at least 1, never above `max`).
- `permissions_message(permissions)`: the `InputPermissions` message for some permissions.
- `network(what)` / `crypto(what)`: error mappers to `SessionError::Network` / `Crypto` prefixed by `what`.
- `send(signal, message)`: sends over signalling; a failure here means the server closed the session.

## remote::host::gate
Limits the keyframes forced by `KeyframeRequest` and coalesces those of all guests. Without it every
lost group asked for a keyframe and every keyframe (the biggest frame) overflowed the receiver's buffer
again: a keyframe storm that froze the video for tens of seconds.

Constants:
| name | value | meaning |
|---|---|---|
| `STALE_REQUEST_WINDOW` | 1 s | a request for a group older than the last keyframe sent counts as served if that keyframe left less than this ago (the guest asked before it arrived) |
| `KEYFRAME_MARGIN` | 10 ms | margin of the wait between two forced keyframes, on top of RTT and two intervals |
| `MAX_KEYFRAME_SPACING` | 1 s | maximum wait between two forced keyframes with backoff |
| `MAX_KEYFRAME_BACKOFF` | 4 | consecutive storm keyframes after which the wait stops growing (×2 each: 1, 2, 4, 8 and 16 times the base) |
| `STORM_SPACINGS` | 2 | a request less than this many current waits after the last keyframe left belongs to a storm |

- `KeyframeDecision`: `Now` (force a keyframe now), `Later(d)` (force it after `d`: one left recently;
  requests in between are grouped into it), `Ignore` (already served: a keyframe is on its way or one is
  deferred).
- `KeyframeGate` rules:
  - A request for a group older than the last keyframe sent, if that left less than
    `STALE_REQUEST_WINDOW` ago, is already served.
  - If one was requested and has not left yet, or one is deferred, the request is grouped with it. A
    requested keyframe that did not leave within `MAX_KEYFRAME_SPACING` counts as lost (the encoder was
    not there yet) and can be requested again.
  - Between two forced keyframes at least `RTT + 2 intervals + margin` must pass since the previous one
    finished leaving (the time to arrive and to know whether it arrived), doubled with each keyframe
    forced in a storm up to `MAX_KEYFRAME_SPACING`; earlier requests are deferred to that moment.
  - A storm is a request less than `STORM_SPACINGS` waits after the last keyframe left: that
    keyframe did not fix the stream (it overflowed the receiver, or was lost itself). A request
    after that is a new, independent loss: the keyframe goes at once and the backoff starts over.
    Before, any two forced keyframes less than 1 s apart counted as a storm, so independent losses
    a few hundred ms apart climbed to 16 × base: 770 ms at RTT 5 ms and 60 fps, the 2–51 frames
    the field guest dropped waiting for a keyframe.
- `on_sent(group, at)`: the keyframe of `group` finished leaving at `at`.
- `on_request(group, rtt, interval, now)`: decides what to do with a request for `group`.
- `on_resume(rtt, interval, now)`: keyframe for a guest turning its video back on: like a request but no
  earlier keyframe serves it (it was not receiving them); same wait and backoff as requests, so toggling
  video quickly does not force keyframe after keyframe on everyone else.
- `fire_deferred(now)`: launches the deferred keyframe (counts as forced for the backoff).

## remote::host::links
Host media connections: one per guest, over whatever path exists (the relay only forwards packets of that
same connection).

- `GuestLink`: emitter of the connection with a guest (`MediaSender`), its control sender, its
  `VideoState`, and the last `CodecSelected` it received (codec and format): when turning video on, if it
  is the current one, it only needs a keyframe.
- `VideoState` (a guest can switch its video off with `ControlMessage::VideoPaused`):
  - `On`: receives it.
  - `Paused`: switched off: receives no video (nor FEC, repairs or probes), does not count for the rate
    or the codec, and its input is not applied.
  - `Resuming`: turned back on and the codec is being renegotiated with it: counts for the codec and for
    encoding but receives nothing yet (what leaves now could be in a codec or format it does not decode,
    and opening it would fail).
  - `AwaitingKeyframe`: already has the `CodecSelected` of what is being encoded: starts receiving with
    the next keyframe (earlier frames are useless without it).
- `Target`: a destination of the encrypted frame (a sender and its guest's controls).
- `Links` (by `GuestId`):
  - `targets()`: video destinations: guests in `On`.
  - `connected()`: number of connected guests.
  - `watching()`: connected guests with video not `Paused`; with none, nothing is encoded.
  - `admit_on_keyframe()`: with a keyframe about to leave, those `AwaitingKeyframe` become `On`.
  - `contains`, `watches(guest)` (connected and video not paused, even if not receiving yet),
    `misses_video(guest)` (connected and not `On`).
  - `controls`, `guest_controls`, `senders`, `connections` (connections carry the host's control
    datagrams, e.g. the numbered cursor).
  - `min_target()`: bitrate for the encoder: minimum of the senders' targets of those receiving video,
    FEC discounted (`MediaSender::encoder_target_kbps`). A paused guest does not slow others down.
  - `status()`: path, remote address, RTT and target of each guest (`LinkStatus`, for its `GuestStatus`).

## remote::host::start
`start` (see `remote::host`). Codecs need an even size: odd dimensions are trimmed by one column or row,
like every captured frame (a 1199×808 window becomes 1198×808), instead of failing to open. Errors
(`SessionError::Media`): video under 2×2 or zero fps/bitrate ("the video needs at least 2×2 pixels, fps
and bitrate, not W×H at F fps and B kbit/s"), no encoder ("no encoder is available with the given
options"), nothing to capture ("there is nothing to capture"), capture errors. Zero copies: the capture
delivers what the preferred encoder imports; if a different encoder is negotiated that cannot import it,
that one downloads the image to CPU (copies are counted). With 4:4:4 or HDR requested, capture goes to
CPU: those conversions are CPU ones. The initial encoder bitrate is `remote::start_kbps(max)`.

## remote::host::sound
- `AudioInfo { game, voice }`: audio tracks the host announces, `(bitrate, ms per packet)`.
- `start_audio(core, links, host_audio, threads)`: starts the host audio threads (`audio-play`,
  `audio-cap`, `voice-cap`). Frame size 20 ms if requested ≥ 20, else 10. Processing already done by the
  platform (Android voice preset) is not repeated; if voice processing cannot be created it warns
  ("no voice processing: …") and voice capture is not started. Game bitrate 0 means
  `DEFAULT_GAME_BITRATE`. Echo cancellation gets the render feed of the player.
- `track_flows(track, sharing)`: whether `track` is sent now: game audio only while something is shared
  (capture stays open to resume instantly, but with "Stop sharing" or in a voice-only room nothing that
  plays on the machine is sent); voice always.
- `HostAudioOut`: `AudioOut` for the host: sends each sealed audio datagram over every guest connection
  (the room voice is heard by every guest; the voice permission is for speaking). `speaking` updates the
  talker 0 and sends `VoiceState { guest: 0 }` to all.
- `voice_permitted(core, out)`: fills `out` with the guests with voice permission.
- `send_to(links, datagram, exclude)`: sends `datagram` to every guest except `exclude`, each over its
  connection; returns whether it left to anyone.

## remote::host::voice
`voice_reader(ctx, conn, only)`: reads the voice arriving over `only`'s connection: decrypts it (SFrame)
to check it is really from that guest's leaf and to play it, checks its voice permission (without it, it
is neither heard nor forwarded), and forwards it unchanged to the other guests (hearing the room needs no
permission). A frame sealed by another leaf is dropped and logged once per connection (`voice from
this guest dropped: sealed by another leaf`); a frame that does not decrypt (normal during a key
rotation) only at debug level. Ends by itself when the connection or the session closes.

## remote::host::send
- `join_all(futures)`: awaits all futures (no `futures` crate: a `poll_fn` that polls all of them).
- `send_loop` (`send` thread): encrypts each frame once and hands it to every sender; then sends each
  guest the host timestamps (`FrameTiming`: captured, encoded, encrypted, sent in that sender's clock).
  Groups are consecutive per link: the receiver takes a gap as a lost group. A stalled link (its QUIC
  queue older than `STALE_QUEUE`) does not get the frame: it would leave late and delay the keyframe
  that fixes it. While stalled, keyframes are requested, so the first frame that leaves when the queue
  drains is one (the receiver treats unsent groups as lost without waiting for the keyframe). A sent
  keyframe is reported to the `KeyframeGate`. Stops after `frames` frames if set.

## remote::host::ctx
`HostCtx`: state shared by the host tasks.
- Fields: `video` (room video; max resolution and fps change with `Command::Video`), `gate` (limit of
  forced keyframes), `pending` (epoch key pending install: the last guest added), `relay_info` (`None` if
  the server does not give one: quota exhausted or no relay), `relay_binding` (while alive, each guest is
  reachable at its virtual address), `encoders` (what can be chosen; change with `Command::Video`),
  `max_kbps` (maximum bitrate; `video.bitrate_kbps` at open), `format_note` (last warning of why video
  is not in the requested format), `guest_caps` (what each connected guest decodes, once said or after
  the timeout), `current` (codec, backend and format in use; its lock serialises renegotiations),
  `audio_info`, `announced_sharing` (last `Sharing` value announced; its lock orders the broadcast and
  the one to a new guest: none leaves with an older value than one already sent), `moving` (the room is
  being handed over: the `MoveToRoom` new connections also receive).
- `relay_unavailable(problem)`: the server removed the relay from the room (quota exhausted; it stops
  forwarding itself): forgets relay info and binding, emits `RelayUnavailable(problem)`.
- `relay_addr(guest)`: virtual address of `guest` through the relay, if the room is bound.
- `video()`, `stream_size()`: size of the sent stream (announced by `HostFrameSize` and `CodecSelected`):
  the capture reduced to the cap if it does not fit (`LoopbackConfig::stream_size`); before the first
  frame, the cap.
- `broadcast(message)`: a control message to every connected guest.
- `announce_sharing()`: if the source changed between sharing something and nothing since the last
  announcement, tells all guests (`Sharing`).
- `send_sharing(control)`: `Sharing` to a guest that just connected, ordered with the broadcasts: if it
  changed, everyone (it is already in the links) is told first and then it, so the last it gets is the
  current value.
- `announce_frame_size(size)`: `HostFrameSize` to all.
- `sender_config()`: sender config; start rate is `remote::start_kbps(max)` (8 Mbit/s until the first
  `Feedback` measures the link: starting at the maximum or its half filled a slower link's queue with
  the first, biggest, keyframe).
- `relay_max_kbps(max)`: sender maximum towards a guest through the relay: `max`, or less if the room has
  a relay limit (`RelayToken::max_kbps`). The relay drops whatever exceeds it, FEC included, so the target
  leaves room for the highest repair (`MAX_REPAIR_RATIO`): aiming above only produces losses that rate
  control takes as congestion.
- `link_max_kbps(sender, max)`: `max` direct; through the relay, with its limit.
- `install_pending()`: installs the pending epoch (last guest added) and updates headers;
  `install(epoch, keys)`: installs an epoch and sets the epoch hint of every sender.
- `update_active()`: encode while someone watches: with no guests, or all paused, the encoder rests
  (capture continues, to have the image on return).
- `is_member(guest)`.

## remote::host::video
- `HostCtx::change_video(change)`: other encoders, max bitrate, max resolution or fps with the room open.
  Bitrate goes straight to rate control (each link with its relay limit); the rest reopens the encoder
  (a keyframe) with `renegotiate` after clearing the current codec (so a change of only backend, size or
  fps also applies even if the same codec results). Guests follow: the new size reaches them in the
  stream (their decoder takes it from the keyframe) and in `CodecSelected`, and new fps adjust their
  deadlines. Resize updates the running capture options (and the ones adopted later by
  `switch_capture`), sets each sender's frame interval when fps change, and sends `HostFrameSize` if the
  visible stream size changed (the capture reduced to the new cap; the `encode` thread announces again
  if the capture changes later, e.g. the synthetic one). Warns about guests whose capabilities are below
  what is sent ("guest N supports up to W×H at F fps and W×H at F is being sent").
- `HostCtx::set_video_paused(guest, paused)`: guest switched its video off or on (`VideoPaused`). Off:
  its link leaves video targets, rate and codec; its input is discarded (pressed keys released; its
  gamepad stays in its slot, idle); a renegotiation follows (a better codec may fit the others). On:
  `Resuming`, counts again and renegotiates with it (the encoder only reopens if codec or format change);
  it receives from the first keyframe after having the `CodecSelected` of what is encoded
  (`VideoState`, `keyframe::resume_video`).
