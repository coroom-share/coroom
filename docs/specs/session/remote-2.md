# coroom-session: remote::session::access, remote::session::host_ops, remote::session::messaging, remote::session::lifecycle, remote::wire, remote::negotiate, remote::negotiate::convert, remote::negotiate::capabilities

## remote::session::access

Accessors: `set_software_decoder(on)` (guest: software-only decoding or back to all decoders, before start or live: decoder reopens at once, no reconnect); `audio()`; `events()` (each event reaches only one consumer); `ledger()`; `video_counters()` (diagnostics/tests); `fingerprint()`; `room_code()` (host: once the server creates it; guest: the one used); `epoch()`; `own_leaf()` (`None` until the session is in the group); `key_ring()` (shared: changes affect the session); `sframe()`; `guests()` (host); `link()` (guest); `input()` (guest input, for window or script; no-op on host); `input_key_check(peer)` (peer: guest id for host, `0` = host for guest); `summary()` (latency summary now, with link on the guest; after `close`, the final one); `is_finished()` (by frames, error, kick or close); `wait(timeout)`; `end_reason()` (error, kick or room close; falls back to pipeline failure as `Media`); `chat_epoch()` (newest chat key epoch); `chat_key()` (diagnostics/tests: whoever seals with it must use a nonce the session does not); `set_preview(tap)` (host capture preview, `crate::preview::PreviewTap`; `None` removes; before or after start); `set_preview_enabled(on)` (UI says whether preview is visible; hidden, the tap reduces nothing).

## remote::session::host_ops

Host only (`HostOnly` otherwise): `invite(user)` (server checks you are friends and they are online, else a warning arrives); `decline_join(user)` (to a `JoinRequested`; to let them in, just `invite`); `host_control()` (needs a running session); `switch_capture`, `set_app_audio`, `set_video` (delegate to `HostControl`); `offer_handoff(guest)` (answer arrives as `HandoffReply`); `cancel_handoff(guest)` (`HandoffCancel`: if the guest already opened its room it closes it and stays); `move_to_room(code, host_name)` (sends every guest to room `code` of `host_name`, the new host too as confirmation, and later joiners as they connect; caller closes the room once `MoveWaiter::wait` says nobody is left; rejects an invalid room code; host name truncated with `host::truncate_name`); `clear_chat()` (history included; `ChatCleared` here and on every guest).

## remote::session::messaging

- `set_video_paused(paused)` (guest only, `GuestOnly`): turns video off/on without leaving. Off: host stops sending it video (stops encoding if nobody else watches), ignores it for rate and codec, drops its input; audio, voice, chat and control continue. On: host renegotiates codec counting it and sends an intra (rate-limited like forced intras); time to first decoded frame is logged in the ledger. Caller pauses local input (as when leaving video for another page). Not remembered across sessions. Everything happens under the link lock: a new connection publishes its control and repeats the state under the same lock (`guest::receive`), so the host always ends with the latest. On resume: the receiver resyncs the video track (the host kept numbering groups for others; the first to arrive is the new base, not a gap of hundreds of lost groups that rate control would take as loss and lower everyone's rate); the codec held while off is applied if this guest announces it (otherwise the new negotiation brings another). Without connection (or reconnecting) the next connection says it; a failing send is a dropping connection, the next one repeats it.
- `video_paused()`.
- `reconnect()` (guest only): drops the current connection and rejoins now (same path as auto-reconnect: `Reconnecting`, then `Reconnected`); decode and present threads continue.
- `send_chat(text)` (both roles): validates text (`chat::validate_text`: not empty, at most 2000 chars, no control chars), rate limit (`CHAT_RATE_MESSAGES` per `CHAT_RATE_WINDOW`) and that control and keys exist; else `SessionError::Chat` with its `ChatError` (`Ended`, `Opening`, `NoHost`, `NoKeys`, `TooFast`, `Failed`, or a `validate_text` kind). The message appears as `ChatMessage` with `own` when the host distributes it (immediately on the host).
- `reply_handoff(code)` (guest only, `Network("only a guest replies")`): answers `HandoffOffered` with the code of the room it already opened (or `None`). The reply is queued waiting for space (`send_wait`), never lost with a full control queue; with a code, the caller must not leave this room until the host answers (`MoveToRoom` with that code, or room close), so the connection is not cut before it goes out.

## remote::session::lifecycle

`impl Session for RemoteSession`:
- `start()`: `Connecting`; consumes parts and config (second use: ends and `Media("the session was already used")`); builds the runtime (failure: `Network("could not start the network task: …")`); starts `host::start` or `guest::start` (guest stores its room code first); on error ends the session and shuts the runtime down within 500 ms.
- `set_paused(paused)` (host): pauses/resumes input of everyone: while paused everything is dropped and held keys/buttons released (`Job::Paused`).
- `set_permissions(guest, permissions)` (host): applied before injecting its next input and announced (`InputPermissions`). Slot must be in `1..=COROOM_MAX_GAMEPADS` and free (`InvalidPermissions`), unknown guest `UnknownGuest`. Warns if the guest has no pairwise input key yet and gets input permissions (its input is rejected until set).
- `kick(guest)` (host): `UnknownGuest` if absent.
- `close()`: sends `Close`, waits up to 3 s for the main task, joins threads (warns on panicked ones), shuts the runtime down (1 s), keeps the final summary, ends the session.
- `Drop` closes if a runtime or threads remain.

## remote::wire

Content of signaling `Mls { payload }` messages. The server forwards `payload` without interpreting it (it is the MLS *delivery service*). Besides MLS messages it carries the two HPKE pieces of the host<->guest pairwise secret (the input key), so the first byte gives the type:

| Type | Byte | Body | Direction |
|---|---|---|---|
| `Payload::Commit` (`COMMIT`) | `0x01` | MLS commit (signed `PublicMessage`, RFC 9420) | host -> each member |
| `Payload::Welcome` (`WELCOME`) | `0x02` | MLS `Welcome` with the tree | host -> new guest |
| `Payload::HostPqKey` (`HOST_PQ_KEY`) | `0x03` | host X-Wing key signed with its identity (`hpke::signed_pq_key`, 1216 + 64 B) | host -> new guest |
| `Payload::PairwiseOffer` (`PAIRWISE_OFFER`) | `0x04` | guest-signed HPKE `PairwiseOffer` (`PairwiseOffer::to_bytes`) | guest -> host |

No change to `proto::signal` or the server is needed: all four are opaque to it. None is secret on its own (MLS path secrets and the HPKE encapsulation are already encrypted) and all are signed by their sender, so the server cannot forge them. An unprefixed MLS message starts with version `0x0001`, so it never decodes as a type.

- `Payload::decode(bytes)`: splits type and body; `None` for an unknown type or empty body. `encode()`: type prefix + body.
- `require_pq_offer(offer)`: the guest's pairwise offer must use X-Wing; the host always publishes its signed X-Wing key, so an X25519 offer can only come from an on-path downgrade (`docs/development/security.md`, finding C-1). Error `HpkeError::UnsupportedKem`.
- `host_recipient(host_pk, signed_key)`: host X-Wing recipient from its signed key, **no fallback** to X25519: a bad signature means tampering (finding C-1) and no input key is set up.
- `pairwise_info(room_code)`: HPKE `info` of a room's pairwise secret: `"coroom input v1\0" || room_code`, binding it to the room code (both identities already enter the `info` built by `coroom-crypto`).

## remote::negotiate

Codec negotiation and translation between `coroom-codec`/`coroom-capture` types and `proto` control messages (`proto` depends on no other crate). The guest announces what it decodes (`ControlMessage::Capabilities`) right after `Hello`; the host picks with `choose_codec` the best codec it encodes and all connected guests decode, announces it (`ControlMessage::CodecSelected`) and starts or switches the encoder. One stream for everyone (no simulcast).

Preference order: first what the host encodes in hardware, then what all guests decode in hardware, then AV1 -> HEVC -> H.264 (`docs/development/architecture-stack.md`). So a host with NVENC H.264 and software SVT-AV1 picks hardware H.264, and two GPU-less machines pick AV1 (SVT-AV1 -> dav1d) before H.264 (OpenH264).

- `choose_codec(host, guests)`: best codec by score `(host_hw, all_guests_hw, reverse preference rank)` among codecs the host encodes and every guest decodes; `None` without guests or without a common codec.
- `choose_format(codec, candidates, host, guests)`: first of `candidates` (preferred first: HDR10, 4:4:4, always 4:2:0 SDR last) that the host encoder supports and **all** guests accept (they say so in `Capabilities`, by their decoders and Settings); 4:2:0 SDR otherwise.
- `format_shortfall(codec, wanted, chosen, host, guests)`: why video is not in the wanted format but in `chosen`: the host encoder cannot ("this computer does not encode {codec} in {wanted}") or named guests do not accept it ("… does/do not accept it (turned off in Settings → Video on their computer, or their computer does not decode it in {codec})"), wrapped as "You asked for {wanted}, but the video is in {chosen}: {reason}."; `None` if equal or nobody to blame.
- `shape_to_message(shape)`: capture cursor shape as control message; `None` if a side exceeds `CURSOR_MAX_SIDE`/u16.
- `shape_from_message(shape_id, (w, h), (hx, hy), rgba)`: received shape, validated (`CursorShape::is_valid`).

## remote::negotiate::convert

`format_to_wire` / `format_from_wire` (`VideoFormat` <-> `(control::Chroma, control::ColorSpace)` of `CodecSelected`), `codec_to_wire` / `codec_from_wire`, and private `decoder_to_wire` / `decoder_from_wire` (`DecoderBackend`). All are exhaustive one-to-one maps (round-trip identity).

## remote::negotiate::capabilities

`GuestCapabilities`: what a guest decodes and up to what size: `decoders` (preference order), `max_width`, `max_height`, `max_fps`, `yuv444` (codecs accepted in 4:4:4), `hdr10` (codecs accepted in HDR10), `can_host` (can take over the room; the Android guest cannot).
- `MAX = (3840, 2160, 240)`: default limits (4K at 240 fps). `new(decoders)`: with default limits, `can_host = true`.
- `from_decoders(set, yuv444, hdr10)`: what `set` decodes and, if requested (guest Settings), codecs accepted in 4:4:4 / HDR10: those whose preferred decoder decodes that format (`DecoderSet::preferred_supports`). Accepting a format never moves a codec from GPU to CPU: with HEVC 4:4:4 on FFmpeg's `hevc`, a guest without 4:4:4 on NVDEC decoded 1440p120 at under half the rate.
- `accepts(codec, format)`: default format always; HDR only 4:2:0 and if listed in `hdr10`; otherwise listed in `yuv444`.
- `h264_fallback()`: assumed for a guest that announces nothing within `CAPABILITIES_TIMEOUT`: software H.264, which anyone decodes, and `can_host = false` (unknown).
- `to_message()` / `from_wire(caps)`: to/from the control message.

## SessionWarning

What `SessionEvent::Warning` carries: a kind with only the data the screen needs; the raw detail
(errors, server text) is logged by `Core::warn_with` and never sent. `who` is a guest's display
name (empty: unknown). `Display` is a short English line for the log and the command line.
- Audio: `NoVoice`, `NoVoiceProcessing`, `NoGameAudio`, `GameAudioMixed` (the source cannot pick
  one app), `GameAudioStopped`, `AudioFailed`.
- Input: `InputDenied`, `InputFailed`, `PadNotCreated { who, slot }`, `GuestInputDisabled { who }`
  (no pairwise input key, an invalid offer or no X-Wing key), `HostKeyUnverified`, `InputKeyFailed`.
- Room: `Encryption` (epoch keys, MLS commit, chat key), `ChatSendFailed`, `ChatClearFailed`,
  `SameIdentity { who }`, `GuestJoinFailed { who }`, `GuestUnreachable { who, relay }`,
  `GuestConnectFailed { who }`, `ServerNotice`, `HandoffReplyFailed`, `Internal` (a thread panicked).
- Video: `GuestVideoLimit { who, width, height, fps }`, `NoCommonCodec`, `VideoFormatReduced`,
  `EncoderFailed { codec }`, `CaptureStalled { secs }`.
- Log only (never a `Warning`): audio counters unavailable, removing a guest from the group failed,
  a guest that did not send its capabilities in time (H.264 is used), a permission change before the
  guest's input key exists.
