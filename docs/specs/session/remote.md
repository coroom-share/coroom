# coroom-session: remote, remote::limits, remote::quality, remote::config, remote::event, remote::event::display, remote::status, remote::video, remote::command, remote::core_state, remote::core_state::ops, remote::network, remote::host_control, remote::session

## remote

Remote session: the host shares its screen with guests over QUIC, directly or through the server relay, with media end-to-end encrypted. `RemoteSession` implements `Session` for both roles.

- **Host** (`RemoteSession::host`): creates the room through signaling and the MLS group (`coroom_transport::crypto::RoomGroup`). For each guest that enters (`PeerJoined`) it adds it to the group (commit to existing members, `Welcome` to the newcomer, both via `Mls`), publishes its signed X-Wing key, exchanges candidates and connects (`Connector`; through the relay if NAT punching fails or relay is forced). Guests enter approved with view + voice permission, or view-only if the room wants them muted (`Permissions::on_entry`). Local pipeline reused: capture -> encode -> **SFrame** (once per frame) -> one `MediaSender` per guest (direct or via the relay, which only forwards). Encoder bitrate = **minimum** of all guests' targets (each `RateController` applies its own hysteresis); a `KeyframeRequest` asks for an intra.
- **Guest** (`RemoteSession::guest`): joins with its `KeyPackage`, builds the group from the `Welcome`, installs media keys, starts the HPKE pairwise secret (stored by the session; used by input), connects and presents: `MediaReceiver` -> SFrame -> decode -> `FrameSink`.
- **Kick and leave**: host kicks with `Session::kick` (or sees a guest leave): `remove_member` -> new epoch installed immediately; the removed guest processes the commit, knows it is out, stops presenting and cannot decrypt the new epoch.
- **Threads/tasks**: a small multi-thread `tokio` runtime (two threads named `coroom-net`) for signaling, MLS, HPKE and transport; the synchronous pipeline threads (`capture`, `encode`, `send` on the host; `decode`, `present` on the guest) talk to it through "latest wins" channels. The `send` thread encrypts and hands the frame to every sender with `Handle::block_on`.
- **Key rotation on join**: the host installs the new epoch when the new guest connects (not when the commit is created). By then existing guests have processed the commit (sent before the `Welcome` over the same signaling), so they lose no frames; the newcomer can only decrypt the new epoch and receives nothing before connecting. On **leave/kick** the new epoch is installed at once (locking the leaver out comes first); others may lose a frame until they process the commit, then ask for an intra.
- **Codec and cursor**: the guest announces what it decodes (`Capabilities`) when opening control; the host creates no encoder until it knows the first guest's capabilities (or `CAPABILITIES_TIMEOUT`, then H.264), picks the best common codec with `choose_codec`, announces it (`CodecSelected`) and steps down to the next common one if a guest joins that cannot decode the current one (encoder restart; everyone gets the change and an intra). The guest creates its decoder on `CodecSelected` and recreates it if it changes. The capture cursor travels over control (`Cursor` at most every `CURSOR_PERIOD`, only on change; `CursorShape` once per shape) and the guest draws it with its real shape.
- **Latency**: the host sends its stage timestamps over control (`FrameTiming`, in its `MediaSender` clock); the guest maps them to its clock with the `Ping`/`Pong` offset, so its `LatencyLedger` has all eight stages per frame.
- **Input (`input`)**: the guest opens the input stream and sends keyboard, mouse and gamepad encrypted with the pairwise secret (`GuestInput`); the host opens them, applies permissions (`Session::set_permissions`, with `InputPermissions` to the guest), pause (`Session::set_paused`) and kick, and injects into the `InputSink` of `RemoteSession::host_with_sink` (platform sink with `RemoteSession::host`). Input latency (`received - sent`, session clock) appears in both summaries (`InputReport` to the guest every second).
- **Audio and voice (`audio`)**: with `with_host_audio` the host sends game audio (`Audio` track) and its voice (`Voice` track), hears guests with voice permission (`Permissions::voice`) and forwards it encrypted to the others; with `with_guest_audio` the guest hears the game in sync with video plus voices, and speaks if allowed. `RemoteSession::audio` gives the controls (mute mic or game, push-to-talk) and who is talking. All host `MediaSender`s share the clock origin (`Core::clock_origin`): audio capture timestamps use that clock.
- **Chat (`chat`)**: plain text over the control stream in a star (guest -> host; host fixes order and time and forwards to everyone), end-to-end encrypted with the MLS epoch chat key so neither server nor relay can read it. `send_chat`/`clear_chat` (host) send; `SessionEvent::ChatMessage`, `ChatHistory`, `ChatCleared`, `ChatRejected` report what arrives. Works as soon as there is control and keys, before video. A message may carry a picture, which travels sealed on a stream of its own (`send_chat_image`, `SessionEvent::ChatImage`; `docs/specs/session/chat-images.md`).
- Never call `Session::start` or `Session::close` from inside a `tokio` runtime (the session owns one).

Re-exports kept at `remote::*`: `AudioControl, GuestAudio, HostAudio, TalkMode, VoiceInput, talker_label` (audio), `CHAT_RATE_MESSAGES, CHAT_RATE_WINDOW, ChatAuthor, ChatLine` (chat), `HostPadState` (= `proto::control::PadState`), `GuestInput, PadReport, eis_provider` (input), `GuestCapabilities, choose_codec` (negotiate), `CandidateClass, CandidateOutcome, CandidateReport` (transport), plus everything listed below. Crate-internal re-exports: `Command`, `Core`, `lock`, `Started`, `advertised_candidates`, `start_port_mapping`, `watch_port_mapping`, `mapping_report`.

## remote::limits

| Item | Value | Meaning |
|---|---|---|
| `REPLY_TIMEOUT` | 10 s | Max wait for each signaling reply and for the control handshake. |
| `GUEST_FRAME_INTERVAL` | 16 667 µs | Frame interval the guest assumes for reassembly deadlines until `CodecSelected` gives the host fps (with fewer fps, deadlines only get tighter, never longer). |
| `RATE_PERIOD` | 100 ms | How often the host recomputes encoder bitrate and guest status. |
| `CAPABILITIES_TIMEOUT` | 3 s | Host wait for a guest's capabilities before assuming H.264. |
| `CURSOR_PERIOD` | 8 ms | Minimum period between two `Cursor` (125 Hz, `proto::control::CURSOR_MAX_HZ`). |
| `QUALITY_PROBE` | 1 s | How long the guest measures RTT to the host for `SessionEvent::QualityEstimate`; runs in parallel with video (capabilities are sent right after connecting; previously this whole second was waited first). |
| `MEDIA_WATCHDOG` | 3 s | Guest, codec already chosen: time without any host datagram or `Pong` reply (one `Ping`/s) after which the connection is considered dead and reconnects, without waiting for QUIC `IDLE_TIMEOUT` (8 s). With a still screen there is no video but `Pong`s continue. |
| `CURSOR_DATAGRAM_FRESH` | 400 ms | Guest: after a `Cursor` arrived by datagram, stream copies are ignored for this long (they may be stale positions held back by a loss). Several times `CURSOR_STREAM_PERIOD`. |
| `CURSOR_STREAM_PERIOD` | 100 ms | Host: minimum period of the `Cursor` copy on the control stream (numbered datagrams carry positions at `CURSOR_PERIOD`; the stream is the fallback). |
| `QUALITY_PING_PERIOD` | 100 ms | `Ping` period during the quality probe. |
| `MAX_RECONNECT_ATTEMPTS` | 5 | Guest reconnect attempts before giving up. |
| `RECONNECT_BASE_DELAY` | 500 ms | Wait before the first retry; doubles each time. |
| `UNLIMITED_KBPS` | 500 000 | Cap of "Auto, no cap" bitrate: rate control rises while the path does not queue, until the link is full. Technical ceiling, not expected to be reached (hardware 4K60 near-lossless stays below). |
| `SOURCE_START_DEADLINE` | 10 s | Deadline for a new source that does not wait for the user (`Capturer::start_may_wait_for_user`) to start. |

- `start_kbps(max)`: starting bitrate = 8 Mbit/s (the "good" 1080p60 of `docs/development/architecture.md` §2.1) or `max` if lower (`clamp(1, 8000)`). Only number not derived from a measurement: after the first `Feedback` rate control climbs 5 % every 100 ms up to what the link delivers. Starting at half the max (40 Mbit/s uncapped) sent the first, biggest intra at an untested bitrate.
- `min_kbps(max)`: one tenth of max, clamped to 100..=500 kbit/s and never above `max(1)`. Bitrate has no cap (always `UNLIMITED_KBPS`), so the minimum cannot derive from the max: an 8 Mbit/s floor flooded a 3 Mbit/s link.
- `reconnect_delay(attempt)` (from 1): `RECONNECT_BASE_DELAY * 2^(attempt-1)`, exponent capped at 10: 0.5, 1, 2, 4, 8 s. Attempt 0 behaves as 1.

## remote::quality

- `TYPICAL_PIPELINE_MS = 25.0`: typical pipeline added to RTT to estimate overhead (`docs/development/architecture.md` §2.1 and §2.2).
- `QualityLevel` (expected experience by added overhead, `docs/development/architecture.md` §2.1): `Excellent` ≤ 40 ms (shooters, fighting, rhythm), `Good` ≤ 70 ms (action, platformers, co-op), `Acceptable` ≤ 110 ms (strategy, turn-based, casual), `Poor` > 110 ms. Ordered.
  - `from_overhead_ms(ms)`: level for total overhead (RTT + pipeline).
  - `from_rtt_ms(rtt)`: `from_overhead_ms(max(rtt, 0) + TYPICAL_PIPELINE_MS)`; i.e. RTT ≤ 15 / ≤ 45 / ≤ 85 ms.
  - `label()`: level name ("Excellent", "Good", "Acceptable", "Poor"); `Display` prints it.
  - `description()`: which games it suits.

## remote::config

`RemoteConfig`: network configuration shared by host and guest.

| Field | Meaning |
|---|---|
| `server_url` | coroom server URL (`https://coroom.example.com`). |
| `token` | Signaling token: the account session token (`coroom login`, bound to the session identity) or `COROOM_DEV_TOKEN` against a dev-mode server. |
| `trust` | Server certificate trust: fingerprint of the dev self-signed cert, or roots. |
| `force_relay` | Skip direct connection, always use the server relay. |
| `port_mapping` | Ask the LAN router to open the `Endpoint` UDP port (PCP, NAT-PMP or UPnP) and advertise its WAN address as candidate (`coroom_transport::nat`). Default true. |
| `bind` | Local UDP socket address; `None` = `[::]:0` (or `0.0.0.0:0` without IPv6). |
| `punch_timeout` | Simultaneous-open NAT punching time before falling back to relay (default `connect::PUNCH_TIMEOUT`). |
| `advertise_candidates` | Candidates advertised instead of the socket's (fixed port forward, tests behind a proxy); `None` = local + reflexive. |
| `room_name` | Visible room name (host only). Default "coroom room". |
| `guests_muted` | Host: guests enter muted (view only) instead of with voice. |
| `quality_probe` | Guest: how long RTT is measured before asking for video (`QUALITY_PROBE`; zero = no wait). |
| `accept_yuv444` / `accept_hdr` | Guest: announce codecs accepted in 4:4:4 / HDR10 (Settings). |
| `can_host` | Guest: whether this device can open a room and become host (announced; e.g. the Android guest cannot, so handoff is not offered). |
| `insecure_no_sframe` | Debug builds only: media without SFrame for the A/B test of `docs/development/architecture.md` §2.3. Both ends must match. Absent in release. |
| `pacing` | Host: per-frame pacing; defaults to `coroom_transport::media` constants; `coroom host` reads `PacingConfig::from_env()`. |

- `RemoteConfig::new(server_url, token, trust)`: defaults above.
- `sframe()`: whether media is SFrame-encrypted (always in release).

## remote::event

`SessionEvent`: what happens in the session, for the UI and CLI.

| Variant | Meaning |
|---|---|
| `RoomCreated { code, fingerprint }` | Host: room created; code to give guests; host identity fingerprint. |
| `GuestJoined { guest, user, name, fingerprint, safety_number, permissions }` | Host: a guest entered; `user` is its server user (`0` in dev mode); permissions it entered with. |
| `GuestConnected { guest, path, remote }` | Host: guest receives media; route and address of guest (or relay) seen from here. |
| `GuestLeft { guest, kicked }` | Host: guest left or was kicked. |
| `Joined { host_name, host_fingerprint, safety_number }` | Guest: inside the room. |
| `Connected { path, remote }` | Guest: connected to the host. |
| `QualityEstimate { rtt_ms, level }` | Guest: RTT measured before asking for video (during `quality_probe`) and expected level (`docs/development/architecture.md` §2.1). |
| `PortMapping { report }` | Router reply to the port-open request (opening a room or joining). |
| `Candidates { guest, candidates, relay_reason }` | Result of each direct candidate and why the relay is used, if it is (guest on connect, `guest: None` = the host; host per guest). |
| `LinkProbe { guest, kbps, lost, sent }` | What the path delivers per the link probe (datagram trains before video); host starts bitrate at a fraction of this. Host emits per guest; guest emits its own (`guest: None`). |
| `Reconnecting { attempt, of, retry_in, reason }` | Guest: connection lost, rejoining (attempt from 1). |
| `Reconnected { path }` | Guest: connected again after `Reconnecting`. |
| `EpochChanged { epoch }` | New MLS epoch (media keys rotated). |
| `VideoCodec { codec, detail }` | Video codec chosen by host / received by guest, with implementation detail. |
| `InputKeyReady { peer }` | HPKE pairwise secret ready with `peer` (guest id for host; `0` = host for guest). |
| `Invited { from_user, from_name, code }` | A friend invites you to their room. |
| `JoinRequested { from_user, from_name }` | Host only: a friend asks to enter; accept with `invite`, refuse with `decline_join`. |
| `JoinDeclined { from_user, from_name }` | The host you asked said not now. |
| `FriendRequested { from_user, from_name }` | Someone just sent a friend request. |
| `Activity { user, activity }` | What a friend is doing now; arrives on connect and on each change; on disconnect only `Presence` arrives. |
| `OwnRooms(Vec<OwnRoom>)` | Rooms this account has open on its other devices (on connect and each open/close; empty when none left). |
| `Presence { user, online }` | A friend connected/disconnected from signaling (also arrives with a room open or inside one, so the friends list does not freeze). |
| `Avatar { user, avatar }` | A friend (or this account elsewhere) changed or removed (`None`) its avatar; new version. |
| `Trouble { trouble, active }` | A failure the room shows while it lasts (`Trouble`, session/readiness.md). |
| `RelayUnavailable(RelayProblem)` | Room has no relay, direct only. `RelayProblem::{Disabled, QuotaExceeded(message), Unusable(error), Stopped(code)}`: the server has no relay, the monthly quota is used up, the relay could not be bound, or it stopped forwarding the room. `Display` keeps the detail for the log; `Core::emit` logs it once as a warning. |
| `Warning(SessionWarning)` | Something went wrong but the session continues; the kind and its data, the detail only in the log (see `SessionWarning` in remote-2.md). |
| `Audio(AudioIssue)` | A mic or output failed; session continues and waits for another to be chosen. |
| `Members(Vec<RoomMember>)` | Guest: who is in the room (host included), on each change. |
| `SourceLost` | Host: the shared source disappeared (app closed, monitor unplugged); room continues sharing nothing, guests go voice-only. |
| `Sharing(bool)` | Guest: host shares something (`true`) or room is voice and chat only (`false`); on connect and each change. |
| `HandoffOffered` / `HandoffCancelled` | Guest: host offers to hand over hosting (`reply_handoff`) / withdrew the offer (redundant if it already opened its room). |
| `HandoffReply { guest, code }` | Host: guest's answer; code of its new (valid) room, or `None` if it declines. |
| `MoveToRoom { code, host_name }` | Guest: hosting moved; join room `code` of `host_name`. |
| `ChatMessage(ChatLine)` | A chat message in host order (own messages also come back this way, with `own`). |
| `ChatHistory { messages }` | Guest, on (re)entering: last messages, oldest first, at most `proto::control::CHAT_HISTORY_MAX`; replaces what was there. |
| `ChatCleared` | The host cleared the chat for everyone. |
| `ChatRejected { reason }` | Host: a guest message was discarded (rate, invalid text, keys of an older epoch, a picture that never arrived or is not what was announced). What `send_chat` refuses comes back as an error instead. |
| `ChatImage { id, state }` | A chat picture changed state (`ChatImageState`): going up, waiting, arriving, ready, failed or gone. |
| `Ended(Option<SessionError>)` | Session ended (`None` = normal close). |

## remote::event::display

`Display for SessionEvent`: one English line (some multi-line) per event, e.g. "Guest 2 kicked; room keys rotated.", "Session ended: {err}.", "Video in AV1 (decodes dav1d).", "Connection lost (...). Reconnecting in 1.0 s (attempt 2 of 5)…", "User 7 connected." / "User 7 disconnected.", "Chat history (N messages):" followed by indented lines, "Chat history: empty.", "The host cleared the chat.". Network/link events are formatted by `event::display::link` (`SessionEvent::fmt_link`); `GuestJoined` uses `permissions_label`.

## remote::status

- `permissions_label(&Permissions)`: permissions in words: "view only", or a comma-joined list of "keyboard and mouse", "gamepad in slot N", "voice".
- `GuestStatus` (guest as seen by the host): `guest`, `user` (`0` in dev mode), `name`, `avatar` version (`None` = none), `public_key` (identity / MLS credential key), `fingerprint`, `safety_number` (host<->guest), `permissions`, MLS `leaf`, `path` once connected, `remote` (other end: guest or, via relay, the server), `rtt_ms` (via relay: host<->relay leg), `target_kbps` (its rate controller), `link_kbps` (link probe at connect), `candidates` (each direct candidate result), `input_key` (pairwise secret exists; without it its input is rejected), `input` (input latency and applied/dropped events), `gamepad` (declared physical pad for its slot), `gamepad_problem` (why its slot's virtual pad could not be created here, shown on its row; `None` if it exists or no slot), `can_host` (announced with capabilities; false until then), `device` (device name if its account was already in the room, `PeerJoined::device`; also appended in parentheses to `name`), `video_paused` (turned its video off: voice only, input paused, pad stays in its slot at rest).
- `PadTransport`: how a guest's physical pad can arrive: `Hid` (raw, with descriptor), `XInput` (wired Xbox, with identity), `Converted` (only converted, per the guest).
- `GuestPad`: `name`, `vendor`, `product`, `transport`, `raw` (goes raw now; else converted to Xbox 360), `note` (`PadNote`: why not raw if requested and impossible).
- `RoomMember` (as seen by a guest, `SessionEvent::Members`): `guest` id (0 = host; used in talker notices), `leaf` (mute its voice with `AudioControl::set_voice_muted`), `name`, `user` (`0` dev mode; used to fetch the avatar), `avatar`, `you` (this device).

## remote::video

- `VideoChange` (live change via `set_video`; every non-`None` field is applied without closing the room or dropping guests):
  - `encoders`: encoders to choose from now (`EncoderSet::probe().only_codec(..)..`): renegotiated with guests; if another codec/backend results it is opened (an intra).
  - `max_kbps`: new max bitrate; every guest rate controller uses it at once.
  - `max_size`: new max resolution (even, non-zero): a capture that picks its size (synthetic) shrinks at once, the encoder reopens with an intra and guests get the new size in-stream (`CodecSelected` and `HostFrameSize` announce it). Screen capture keeps delivering the source size.
  - `fps`: new fps (non-zero): running capture cadence, per-guest sender pacing, encoder (reopened, intra) and guest deadlines.
  - `normalized()`: max resolution rounded down to even sides, as when opening a room (4:2:0 chroma needs whole chroma; a 1199×808 window is no reason to reject).
  - `validate()`: error text if invalid: size below 2×2 ("the maximum resolution needs at least 2×2 pixels, not W×H", naming what was asked, not the rounded value) or fps 0 ("fps cannot be 0").
- private `even((w, h))`: both sides rounded down to even.

## remote::command

`Command` (crate-internal): orders from the UI to the network task. `Kick(guest)`; `Invite(user)` (signaling `Invite`); `DeclineJoin(user)` (host: `JoinDecline`); `PermissionsChanged(guest)` (tell guest, `InputPermissions`); `GamepadMode { guest, slot, raw }` (`GamepadMode`); `GamepadStatus { guest, slot, state, note }` (`GamepadStatus`: how its slot's pad is here); `GamepadOutput { guest, slot, data }` (output report for a raw pad, `GamepadOutput`); `GamepadRumble { guest, slot, rumble }` (`GamepadRumble`); `Video(VideoChange)` (host: other encoders, max bitrate, max resolution or fps); `Reconnect` (guest: rejoin now); `Chat(text)` (host: send an already validated and rate-counted message); `ChatImage { text, image, sealed }` (host: the same with an already sealed picture); `ChatClear`; `OfferHandoff(guest)` (`HandoffOffer`); `CancelHandoff(guest)` (`HandoffCancel`); `MoveToRoom { code, host_name, done }` (send every guest, also later joiners, to room `code`; `done` fires when nobody is left here); `Close`.

## remote::core_state

- `GuestLink` (guest's link to the host): `path`, `connection`, `receiver`, `control` (control sender to the host, e.g. for `VoiceState`), `target_kbps`, `safety_number`, `host_fingerprint`, `host_name`, `host_user` and `host_avatar` (from `Joined`).
- `End` (private): `done` flag and first end `reason`.
- `Core`: state shared between the session, its threads and its tasks. Notable fields: `port_mapping` (router port opened, auto-renewed and removed at end, or its report); `host_input` (host: guest input, from session start); `guest_input` (guest: its input); `decode` (guest: control of the `decode` thread, to switch to software decoding live); `software_decoder` (guest: software-only decoding from the start); `clock_origin` (host clock origin shared by all its `MediaSender`s); `audio` (audio controls and state); `joined_once` (guest: entered the room at least once; only then reconnects); `reconnect_attempts` (guest: consecutive retries without reconnecting); `own_peer_id` (guest: its peer id in the room, from `Joined`; tag of its control datagrams); `cursor_seq` / `cursor_datagram_us` (guest: sequence of the last `Cursor` applied from a datagram, see `guest::control_datagrams`, and when it arrived in µs since `clock_origin`, 0 = none); `audio_tx` (packets to `audio-play` if playing); `commands` (orders to the network task, for the `inject` thread: mode and output of raw pads); `capture_setup` (host: how a capture is started, GPU frames and options, for captures replacing the first); `game_filter` (host: apps whose audio is sent, pending pickup by `audio-cap`); `game_audio` (host: an `audio-cap` thread exists, room opened with game audio); `chat` (per-epoch keys, rate limit and host history); `video_paused` (guest turned video off; every session starts with video on; while off, each new connection repeats it to the host); `video_resumed` (guest: when video was turned back on, until `media_loop` takes it to measure time to first decoded frame); `held_codec` (guest: last `CodecSelected` received while video was off, not applied because the host chose without counting it, maybe something it cannot decode; applied when video turns on, by when the host has renegotiated; its lock also guards changes of `video_paused`).
- `lock(&Mutex<T>)`: lock that survives another thread's panic (state is replaced whole), via `PoisonError::into_inner`.
- `Core::new(role, identity, ledger, sframe)` (visible within `remote`): fresh state, `Idle`.

## remote::core_state::ops

- `clock_us(at)`: `at` in µs of the host clock (only meaningful on the host).
- `emit(event)`: logs at debug and sends to the event channel; `warn(warning)` and `warn_with(warning, detail)` log the warning (and the detail) and emit `Warning`; `guest_name(guest)`: the guest's display name, empty if unknown.
- `state()`; `set_state(to)`: transition if valid, else ignored; `transition(to)` (within `remote`): `InvalidTransition` error if invalid.
- `end(reason)`: ends the session once (first reason wins): `Closed`, emits `Ended`, finishes the pipeline threads, stops guest input, drops audio channel and port mapping. `ended()`; `end_reason()` (within `remote`).
- `install_epoch(epoch, keys)`: installs media keys of `epoch` only if newer than the newest installed; on success stores epoch and emits `EpochChanged`; on failure warns; returns whether installed.
- `link_summary()`: guest link summary (`None` before a safety number exists): path ("not connected" if none), remote, RTT, target kbps, loss %, groups dropped/recovered (FEC + NACK), epoch, safety number, peer fingerprint/name, sframe.

## remote::network

- `input_key_check(secret)`: public check of a pairwise secret: first 16 chars of `SHA-256("coroom input key check" || secret)`; lets both ends confirm they derived the same thing without revealing it.
- `advertised_candidates(config, endpoint, observed, mapping)`: configured candidates, or socket local candidates + reflexive + (if the router replied) its WAN address; sorted, deduplicated.
- private `wan_candidate(config, report)`: router WAN address with the port it opened; if it reported its address but opened nothing and the socket has a fixed port (`bind`, non-zero), WAN address with that port (a manual forward on the router).
- `start_port_mapping(config, endpoint)`: asks the router in the background to open the endpoint port, if configured and relay is not forced.
- `watch_port_mapping(core, task)`: awaits the router request in the background, stores it in `core` (auto-renewed, removed with the session), emits `PortMapping`, and delivers its report on the returned channel. Previously the router was awaited (up to 2.2 s with no answer) **before** advertising any candidate, adding to time-to-first-frame; now local and reflexive candidates go out at once and the router WAN address is advertised later with a second `Candidates` while punching continues.
- `mapping_report(rx)`: the router report when it arrives; pends forever if nothing was requested (so the `select!` branch using it never fires).

## remote::host_control

- `MoveWaiter`: wait of `move_to_room` until every guest left (each leaves on receiving `MoveToRoom`, so by then all have it). `wait(limit)`: `true` if nobody is left or the room ended, `false` if the deadline passed with someone inside (an unresponsive dead link).
- `HostControl` (clonable, usable from any thread; `RemoteSession::host_control`):
  - `switch_capture(capturer, eis)`: changes what is shared with the room open. Starts `capturer` (on Linux may open the portal dialog, so it blocks: call it off the window thread); the `capture` thread adopts it on the next frame; guests see the last image until the new intra. If the room already moved capture to CPU memory (encoder did not read its GPU images), the new one starts that way. `eis` is the EIS connection of its portal session (Linux, from `coroom_capture::share_capturer`): keyboard and mouse move to it. If it does not start, the previous capture continues and the error is returned. Errors: `Network("the session is not running")`, `Network("the session ended")`, `Media("capture: …")`.
  - `set_app_audio(filter)`: changes which apps are heard without cutting audio; needs the room opened with per-app audio (`GameCapture::Apps`), else `Media("the room was opened without game audio")`.
  - `set_video(change)`: changes preferred codec/backend, max bitrate, max resolution or fps live; rejects an empty encoder set; validates what was asked (so the error names "1×1", not the rounded "0×0") and sends it normalized.
- private `start_with_deadline(capturer, target)`: starts the capturer on a separate thread (`capture-start`) waiting at most `SOURCE_START_DEADLINE`: a capture that hangs on start (WGC with an exclusive-fullscreen game did) returns an error instead of hanging the source switch. The thread keeps it and, if nobody waits any more, stops the late-started capture. Captures that may wait for the user start inline.

## remote::session

- `Parts` (private): pipeline pieces waiting for `start` (host: capturer, encoders, video config, input sink, audio; guest: decoders, frame sink, code, frame limit, audio).
- `Started` (crate): what each role starts: main task and named threads.
- `RemoteSession`: host or guest remote session. `Debug` shows role, state, epoch.
- `host(identity, config, capturer, encoders, video, ledger)`: shares what `capturer` delivers, encoded with the best of `encoders` that guests decode, per `video` (`video.bitrate_kbps` is the max; `video.frames`, if set, ends after sending that many frames). Force a codec with `encoders.only_codec(..)`. Starts nothing until `Session::start`. Guest input goes to the platform sink (`platform_sink`, lazy: no portal or pads until some guest has permission).
- `host_with_sink(.., sink)`: like `host` with input injected into `sink` (platform sink with a shared portal session, or a `RecordingSink` in tests). On Windows the guest's absolute mouse (frame-relative) maps to the area WGC captures (monitor or window, wherever it is now).
- `guest(identity, config, code, decoders, sink, frames, ledger)`: joins room `code` (trimmed, upper-cased), announces what `decoders` decode, presents into `sink` (`frames` ends after that many presented).
- `with_host_audio` / `with_guest_audio`: attach audio before `start`; no-op in the other role.
- Private helpers: `new`, `require_host` (`HostOnly`), `require_guest` (`GuestOnly`), `send(command)` (error `Network("the session is not running")` if not started or the task ended).
