# coroom-session: remote::chat, remote::chat::text, remote::chat::rate, remote::chat::wire, remote::chat::state, remote::chat::events, remote::guest, remote::guest::audio, remote::guest::lifecycle, remote::guest::join, remote::guest::run

## remote::chat
Room chat: text validation, rate limit, host-side history, and end-to-end encryption with the
chat key of the MLS epoch (`coroom_crypto::chat`). Neither the server nor the relay can read it.
A message may carry one picture (`docs/specs/session/chat-images.md`).

- **Star topology**: the guest seals its message with the newest epoch key it has and sends it to
  the host on the control stream (`ControlMessage::Chat`). The host opens it, checks that it was
  sealed by that guest's MLS leaf, validates text and rate, stamps the author (guest id, leaf,
  name) and time, stores it and re-seals it as its own for every connected guest, including the
  author, who thus sees it in the host's order and with the host's time (`own: true`). What the
  host writes goes the same way, with the host as author.
- **History**: only in host memory, the last `CHAT_HISTORY_MAX` messages in clear (the host is a
  member and decrypts everything). A newcomer gets them re-sealed with the current epoch in a
  single `ControlMessage::ChatHistory`. Clearing (`ControlMessage::ChatClear`) wipes it for
  everyone; kicking someone does not delete what they wrote. Closing the room discards it.
- **Rate**: `CHAT_RATE_MESSAGES` messages per `CHAT_RATE_WINDOW` per person. The host counts from
  when each message reaches it and drops what exceeds. The guest checks before sending, counting
  from when the host echoes each of its messages back (which is after it arrived), so whatever the
  guest lets out is never dropped by the host even if the network bunches messages. A message the
  host never echoes stops counting after `CHAT_ECHO_EXPIRY`.
- **Epochs**: the host always seals with the newest. A guest that has not processed the commit yet
  keeps what arrives for an epoch it lacks (up to `CHAT_PENDING_MAX`) and opens it on install.

| Item | Meaning |
|---|---|
| `CHAT_RATE_MESSAGES = 10` | max messages per person per window |
| `CHAT_RATE_WINDOW = 10 s` | rate window |
| `CHAT_ECHO_EXPIRY = 20 s` | how long an un-echoed own message counts on the guest (two windows since sent) |
| `CHAT_PENDING_MAX = 64` | max messages kept for an epoch the guest does not have yet |
| `ChatAuthor { guest, leaf, name }` | `guest`: guest id (0 = host), as in `RoomMember::guest`; `leaf`: MLS leaf when written (leaves can be reused after someone leaves); `name`: display name, empty only on the host for its own lines |
| `ChatLine { author, text, at_unix_ms, own, image }` | one message (`SessionEvent::ChatMessage`/`ChatHistory`); plain text with newlines and emoji, empty only next to a picture; Unix ms set by the host; `own`: written by this device; `image`: its picture, if any (`ChatPicture`). `Display`: `"{name}: {text}"`, `"You: …"` for own unnamed, `"Host: …"` for others unnamed; a picture shows as its `label()` before the text |
| `unix_ms_now()` (crate) | system clock Unix time in ms, 0 if before the epoch |

## remote::chat::text
- `validate_text(text) -> Result<String, ChatError>`: the text that would be sent, or why not:
  trimmed, `\r\n`/`\r` normalized to `\n`, no control characters except newline and tab, within
  `CHAT_TEXT_MAX_CHARS` characters and `CHAT_TEXT_MAX_BYTES` bytes (inputs above twice the byte
  limit are rejected up front): `Empty`, `TooLong { chars }`, `ControlCharacters`. Tests:
  `remote::chat::tests::text::texts_are_trimmed_and_checked`.
- `validate_caption(text)`: the same, except that an empty text is fine: the text of a message
  with a picture.

## remote::chat::error
`ChatError`: why a message was not sent; apps match it for a translated sentence, `Display` (English)
is for the log and the CLI. `Empty`, `TooLong { chars }`, `ControlCharacters` (from
`validate_text`); `TooFast { wait_secs }` (own rate limit; `ChatError::too_fast(wait)` rounds the
wait up, at least 1 s); `Opening` (host, room still opening); `NoHost` (guest, no control link yet);
`NoKeys` (guest, no chat epoch yet); `Ended` (the session ended); `Failed(detail)` (encoding,
sealing or sending failed); `ImageTooLarge { bytes }`, `ImageInvalid` (from `check_picture`);
`TooManyImages { wait_secs }` (own picture allowance; `ChatError::too_many_images(wait)`). Tests: `remote::chat::tests::rate::the_rate_limit_allows_ten_messages_every_ten_seconds`,
`remote::chat::tests::text::chat_events_render_as_text`.

## remote::chat::rate
`RateLimiter` (crate): one person's limit, `CHAT_RATE_MESSAGES` per `CHAT_RATE_WINDOW`. Each slot
records when sent and, once confirmed, when; a slot expires `CHAT_RATE_WINDOW` after confirmation
or `CHAT_ECHO_EXPIRY` after sending if never confirmed.
- `check(now)`: `Ok` if one more fits now, else how long until the earliest slot expires.
- `record(now, confirmed)`: notes a message, already confirmed (host, counting on receipt) or
  awaiting the host's echo (`confirm`).
- `try_record`: `check` then `record`; a rejection takes no slot.
- `confirm(now)`: the host echoed the oldest unconfirmed own message; it counts from now.

## remote::chat::wire
- `Opened` (crate): what a guest opened from the host: `Message(ChatLine)`, `History(Vec)`,
  `Clear`; `into_event` maps to `SessionEvent::ChatMessage`/`ChatHistory`/`ChatCleared`.
- `kind_of(message)`: the `ChatKind` and `SealedChat` of a chat control message, `None` otherwise.
- `to_wire`/`from_wire`: `coroom_crypto` `Sealed` <-> proto `SealedChat`. `wrap`: kind -> control
  variant. `sealed_max`: ciphertext limit per kind (`CHAT_MESSAGE_SEALED_MAX`,
  `CHAT_HISTORY_SEALED_MAX`, `CHAT_TAG_LEN` for clear).

## remote::chat::state
`ChatState` (crate, in `Core`): the key ring, host history (in clear), own rate limiter, per-guest
rate limiters (host), pending sealed messages for unknown epochs (guest), and the guest's own ids
in the room (a new one each time it rejoins).
- `install(key, forget_older)` (see `ChatRing::install`), `epoch()` newest epoch, `newest_key()`.

### remote::chat::state::host
- `own_rate(now, confirmed)`: records an own message in the limit or returns the rate message.
- `accept_from_guest(guest, leaf, name, sealed, now)`: opens a guest `Chat` and turns it into a
  history entry with author (name truncated with `host::truncate_name`); time is set by `post`.
  Rejection reasons (English fragments, the host prefixes who sent it): sealed by another leaf;
  too large; sealed with an epoch the room no longer uses (written just as someone was leaving:
  after a departure the host refuses older epochs, since the one who left knows them and could
  forge messages with the relay's help; after a join the previous epoch stays valid); not a chat
  message; invalid text; "the sender is going too fast (more than 10 messages in 10 s)".
- `post(entry, own_leaf)`: stamps the time (never earlier than the last message, so history order
  and time order agree), stores it (bounded to `CHAT_HISTORY_MAX`) and seals it for everyone.
- `history_message(own_leaf)`: the stored history sealed with the current epoch.
- `clear(own_leaf)`: empties the history and seals the clear order.
- `forget_guest(guest)`: the guest left; its limiter is dropped (its messages stay).

### remote::chat::state::guest
- `add_own_guest(id)`: own id in the room (`your_peer_id` of `Joined`).
- `seal_own(own_leaf, text, now)`: seals already-validated text towards the host if there is a key
  ("The chat is not available yet: the room keys are missing.") and the limit allows; only the
  text counts, the host sets author and time. Recorded as unconfirmed.
- `open_from_host(kind, sealed, host_leaf, host_name, now)`: only accepts what the host leaf
  sealed and within size; an epoch newer than the newest known is queued (`Ok(None)`, bounded by
  `CHAT_PENDING_MAX`, oldest dropped); older unknown epochs are errors. Checks entry/history
  limits; an entry with guest 0 and empty name gets the host's signaling name; an echo of an own
  message confirms a rate slot.
- `flush_pending(host_leaf, host_name, now)`: retries what was queued after installing an epoch.

## remote::chat::events
- `install_guest_key(core, key, forget_older)`: guest installs the chat key of the epoch it just
  processed and emits what was waiting for it.
- `on_host_message(core, kind, sealed)`: guest handles a chat message from the host (emit, queue
  or drop with a debug log).

## remote::guest
Guest side of the remote session: joins the room, joins the MLS group, connects, presents; also
plays game audio and voices and talks when allowed.

| Constant | Value / rationale |
|---|---|
| `DISCONNECT_GRACE = 1 s` | wait for the signaling explanation (kick, room closed) after the host connection drops: the QUIC close arrives before the server's notice |
| `KEYFRAME_REQUEST_PERIOD = 250 ms` | minimum gap between `KeyframeRequest`s while no intra arrives (or two RTTs if larger); once an intra arrives a new one may be requested right away, so a loss right after it does not freeze the picture 250 ms |
| `DECODE_QUEUE_CAPACITY = 16` | compressed frames waiting for the decoder. Every video frame is a reference: dropping one forces an intra and freezes for an RTT or more. After waiting for a retransmission (up to 400 ms, `coroom_transport::media`) the receiver delivers the queued frames at once (12 to 30 fps); with capacity 2 almost all were dropped and every `Nack` ended in an intra (found by the network matrix). With the decoder keeping up the queue is empty and adds no latency; decoded frames are still dropped (only the latest is presented) |
| `MAX_PENDING_TIMINGS = 512` | host timing marks kept while there is no clock offset |

- `start(core, config, code, decoders, sink, frames, guest_audio, handle, commands)` (crate):
  errors with `Media("no decoder is available with the given options")` if no decoder; builds
  `DecodeControl` (software-only if forced, nothing to reopen at start), spawns `decode` and
  `present` threads, the audio threads, and the network task `guest_main`.
- `select_codec` (crate, re-exported from `control::codec`).
- `FrameQueue`: sender to the `decode` thread plus a receiver to evict the oldest when full.

## remote::guest::audio
- `start_audio`: `audio-play` thread and, with voice, `voice-cap`. Frame size 20 ms if requested
  ≥ 20 else 10 ms. Voice processing skips what the platform already does (Android voice preset);
  failure warns "no voice processing". Echo cancellation feeds the render path. The player maps
  host capture µs to local instants through the media receiver clock (A/V sync on).
- `GuestAudioOut`: the guest voice goes to the host over its connection (direct or relay) as audio
  datagrams tagged with the epoch; `speaking` sends `VoiceState { guest: 0 }`.
- `audio_receiver`: on the `audio-net` thread (`AudioReader`), receives game audio (only from the
  host leaf) and voices (anyone but itself; the host never echoes one's own voice, dropped anyway);
  listening needs no permission, the voice permission is for talking. Datagrams are dropped (not
  accumulated) during the quality estimate, so A/V sync has nothing to trim when video starts.
  With SFrame the sender leaf and track come from the decrypted header.

## remote::guest::lifecycle
- `Exit`: `Closed` (session closed) or `Reconnect` (requested via `RemoteSession::reconnect`).
- `guest_main`: joins the room and, if the connection is lost by the network after having joined,
  rejoins up to `MAX_RECONNECT_ATTEMPTS` times in a row waiting `reconnect_delay` between tries
  (emits `Reconnecting`). A QUIC migration does not get here: the connection survives. Kick, room
  closed or a server rejection end the session. On final exit the link stays as it was so the final
  summary shows it. A close command during the wait ends cleanly; other commands are ignored (the
  attempt is already on its way).
- `should_reconnect`: only `Network` errors, after having joined once, not removed, not stopping.
- `clear_link`: forgets the host connection (UI shows "not connected").

## remote::guest::join
- `SIGNAL_RETRIES = [0.5 s, 1 s, 2 s]`: waits between signaling connection attempts when joining,
  so a cut right at connect time does not lock anyone out (when the room is handed over, the old
  host closes its room and joins the new one almost at once, and the server once cut that
  connection). A server rejection is not retried, nor a rejected server certificate, nor a full
  `REPLY_TIMEOUT` with no answer.
- `connect_signal(config, endpoint)`: the above; a server that never answers is
  `Join(ServerSilent)`, a rejected certificate `Join(IdentityChanged)`.
- `join(core, signal, code, key_package)`: sends `JoinRoom`, waits for `Joined` (other messages
  are kept as backlog; `Error` with `RoomNotFound`/`RoomClosed` -> `Join(NoRoom)`, `RoomFull` ->
  `Join(Full)`, other codes -> `Rejected`; no reply in time -> `Join(ServerSilent)`), records the own peer id (to recognise own chat
  messages, new on every join, and to tag control datagrams), stores safety number, fingerprint,
  host name/user/avatar in the link and emits `Joined`.
- `announce_candidates(config, endpoint, signal, mapping)`: sends local and reflexive candidates
  now (none when forcing relay) and the router WAN ones when the port mapping answers, only if
  they changed.

## remote::guest::run
- `run_guest`: binds the UDP endpoint, starts port mapping, connects signaling, generates the
  KeyPackage, joins, **admits the host before announcing candidates** (if the host dialled before
  the guest's `Connector` started, its handshake would be rejected after the host considered it
  done: in TLS 1.3 the client finishes before the server validates its certificate), announces
  candidates, builds `Room`, replays the backlog and runs the event loop; closes endpoint and
  signaling at the end.
- `event_loop`: signaling events (a drop while the link is direct is only logged, the branch turns
  off and the room goes on: `direct_link`; through the relay or before the link it ends the loop as
  before), commands (close, reconnect; the rest are host-only), connection
  end (`Ok` closes; `Err` waits `DISCONNECT_GRACE` for the reason), 100 ms tick for stopping, stats
  lines (`coroom::stats`) and the grace deadline.

## remote::guest::join_failure
- `JoinFailure::{NoRoom, Full, ServerSilent, IdentityChanged}` (re-exported as
  `remote::JoinFailure`), carried by `SessionError::Join`: why joining failed, for the line under
  the code field. The server answers an expired code like an unknown one (`RoomNotFound`), so there
  is no "expired" kind. `refused(code, message)`, `unreachable(err)` build it.
