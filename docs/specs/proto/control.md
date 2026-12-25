# coroom-proto: control, control::video, control::peer, control::chat, control::message

## control

Control messages between peers (and through the relay), `postcard`-encoded. Module root re-exports
every public item of its submodules (`chat`, `datagram`, `message`, `peer`, `video`), so paths stay
`coroom_proto::control::*`.

- They travel length-framed (`crate::codec`) on the bidirectional control stream of each
  connection. The guest opens it and its first message is always `ControlMessage::Hello`.
- Since v3 the guest announces what it decodes (`Capabilities`) right after the hello, the host
  announces the chosen codec (`CodecSelected`), and the cursor travels apart from video: `Cursor`
  with the position (at most `CURSOR_MAX_HZ`, only on change) and `CursorShape` with the image, once
  per shape.
- Since v4 the host tells each guest what input it may send (`InputPermissions`), the frame size for
  absolute mode (`HostFrameSize`) and, every second, how its input arrives (`InputReport`, for the
  guest overlay).
- Since v5 the host announces each audio track format (`AudioConfig`), whether a guest may speak
  (`VoicePermission`) and who is speaking (`VoiceState`: guest tells host, host forwards to others
  with the speaker id).
- Since v7 `CodecSelected` carries the stream format (`Chroma` and `ColorSpace`: BT.709 SDR or
  BT.2020 PQ, 4:2:0 or 4:4:4) and `Capabilities` says with which codecs the guest accepts 4:4:4 and
  HDR10 (`yuv444`, `hdr10`).
- Since v12 room chat travels in a star: guest sends its message to the host (`Chat`); the host,
  which fixes order and time, forwards it to everyone (author included); to a newcomer it sends the
  last `CHAT_HISTORY_MAX` in one `ChatHistory`, and can clear it for everyone (`ChatClear`). All
  three are sealed (`SealedChat`) with the MLS epoch chat key (`coroom_crypto::chat`): the relay,
  which forwards the control stream, only sees epoch, sealing leaf, counter and size. Plaintext is
  a `ChatEntry` (or a list, for history) encoded with `postcard`.
- Since v14 the host says whether it shares anything (`Sharing`): a room may open with voice and
  chat only, and the sharer can stop without closing it. Host handoff: host offers
  (`HandoffOffer`), guest opens its room and replies with the code (`HandoffReply`), host sends
  everyone there (`MoveToRoom`; the new host too, as confirmation it may leave). Until then the host
  can withdraw the offer (`HandoffCancel`).
- Since v18 rumble of pads not passed raw over HID travels as the state of both motors
  (`GamepadRumble`), at the end of the list so other `postcard` indices do not move.
- Since v23 the guest can turn its video off (`VideoPaused`): host stops sending video (and does not
  count it for rate and codec) and ignores its input, but keeps sending audio, voice and chat. Also
  last.
- Since v24 the host tells the guest the state of the pad of its slot on the host machine
  (`GamepadStatus`): created, paused, or not created and why. Before, the guest only knew raw vs
  converted. Also last.
- Since v25 a chat message may carry a picture (`ChatEntry::image`). No control message changed:
  the picture travels sealed on its own stream (`docs/specs/proto/chat-image.md`).

| Constant | Value | Meaning |
|---|---|---|
| `CURSOR_MAX_HZ` | 125 | max frequency of `Cursor` |
| `CURSOR_MAX_SIDE` | 256 | max cursor shape side in px (256 × 256 × 4 = 256 KiB, below `codec::MAX_MESSAGE_LEN`) |

## control::video

Video codec description types.

- `Codec`: `H264`, `Hevc`, `Av1`. Same as `coroom_codec::Codec` (proto depends on no other crate).
- `DecoderBackend`: `Vulkan` (Vulkan Video), `Nvdec`, `D3D12va`, `D3D11va`, `Vaapi`, `Software`,
  `MediaCodec` (Android; last because `postcard` encodes the variant index). Same as
  `coroom_codec::DecoderBackend`.
- `Capabilities`: what a guest decodes, in preference order, and its video limits:
  `decoders: Vec<(Codec, DecoderBackend)>`, `max_width`, `max_height`, `max_fps`, `yuv444` (codecs it
  decodes in 4:4:4 and wants that way; empty unless asked in Settings), `hdr10` (codecs it decodes in
  HDR10 - 10-bit BT.2020 PQ - and wants that way), `can_host` (whether it can open a room and stay
  as host after `HandoffOffer`; the Android guest does not share, so it is not offered).
- `ColorMatrix`: `Bt709`, `Bt2020` (non-constant luminance). Mirrors `coroom_codec::color::Matrix`.
- `ColorRange`: `Limited` (16-235 at 8 bits), `Full`.
- `ColorTransfer`: `Sdr`, `Pq` (SMPTE ST 2084).
- `ColorSpace { matrix, range, transfer }`; `ColorSpace::SDR` = BT.709, limited, SDR.
- `Chroma`: `Yuv420`, `Yuv444`.

## control::peer

Peer identity, feedback, room members, gamepad status, display sanitising.

- `Role`: `Host` (emits media), `Guest` (receives media).
- `Hello { protocol_version, identity_pk, role }`: initial greeting of a control stream
  (`PROTOCOL_VERSION` and Ed25519 identity key of the greeter).
- `Feedback` (receiver report for rate control and FEC, every 50 ms):
  - `highest_group`: highest group seen on any track;
  - `received_bytes`: cumulative media bytes received;
  - `lost_objects`: cumulative source objects that did not arrive over the network (even if FEC or
    NACK recovered them);
  - `owd_samples: Vec<(u32, i32)>`: per-group arrival samples `(group, µs)`, arrival time of the
    first object in the sender's clock (offset estimated with `Ping`/`Pong`), truncated to 32 bits
    with wrapping arithmetic; the sender subtracts its send time to get one-way delay;
  - `ecn_ce`: cumulative ECN-CE marked packets.
- `Member` (in `ControlMessage::Members`): `guest` (guest id, 0 = host; the one in `VoiceState`),
  `leaf` (MLS leaf: SFrame sender of its voice), `name` (<= `MEMBER_NAME_MAX` bytes), `user` (server
  user, 0 in dev mode; used to fetch the avatar), `avatar` (`api::avatar_version`, `None` = none).
- `MEMBERS_MAX = 64`, `MEMBER_NAME_MAX = 128` bytes.
- `PAD_REASON_MAX = 600`: max bytes of a reason in `GamepadStatus`.
- `PadState` (state of a guest's pad on the host): `Ready` (created; what the guest sends reaches
  the game), `Paused` (created, but host is not applying guest input now: paused or sharing
  nothing), `Failed(String)` (does not exist: host could not create it; reason <= `PAD_REASON_MAX`
  bytes, shown to the guest).
- `display_text(text, max) -> String`: text written by the other end and shown in the UI, made one
  clean line: whitespace becomes a space; control characters and direction/zero-width marks
  (U+200B..U+200F, U+202A..U+202E, U+2066..U+2069, U+FEFF) are dropped; truncated to `max` bytes on a
  character boundary.

## control::chat

End-to-end encrypted chat payloads and limits.

| Constant | Value | Meaning |
|---|---|---|
| `CHAT_TEXT_MAX_CHARS` | 2000 | max `char`s in a chat text |
| `CHAT_TEXT_MAX_BYTES` | 8000 | max UTF-8 bytes (2000 × 4); implied by the char limit, but lets a huge text be rejected without counting chars |
| `CHAT_HISTORY_MAX` | 50 | messages the host keeps and sends to newcomers |
| `CHAT_TAG_LEN` | 16 | AES-GCM tag added by sealing |
| `CHAT_ENTRY_MAX_BYTES` | `CHAT_TEXT_MAX_BYTES + MEMBER_NAME_MAX + 32 + CHAT_IMAGE_ENTRY_MAX_BYTES` | max encoded `ChatEntry`: text, name, `postcard` bound for integers and lengths, and its picture |
| `CHAT_MESSAGE_SEALED_MAX` | `CHAT_ENTRY_MAX_BYTES + CHAT_TAG_LEN` | max ciphertext of `Chat` |
| `CHAT_HISTORY_SEALED_MAX` | `CHAT_HISTORY_MAX * CHAT_ENTRY_MAX_BYTES + 8 + CHAT_TAG_LEN` | max ciphertext of `ChatHistory` |

- `SealedChat { epoch, sender_leaf, counter, ciphertext }`: a chat message sealed with the chat key
  of an MLS epoch (AES-256-GCM). Nonce = `sender_leaf (u32 BE) ‖ counter (u64 BE)`; associated data
  = `epoch (u64 BE) ‖ kind`. `sender_leaf` is the sealer's MLS leaf (author guest towards host; host
  towards guests); `counter` grows with every seal in that epoch; `ciphertext` includes the tag.
- `ChatEntry { guest, leaf, name, text, at_unix_ms, image }`: plaintext of a chat message. `guest`
  (author id, 0 = host, as `Member::guest`), `leaf` and `name` are set by the host; `name` <=
  `MEMBER_NAME_MAX` bytes, empty when the author is the host (the guest already has it from
  signalling); `text` within `CHAT_TEXT_MAX_CHARS`/`CHAT_TEXT_MAX_BYTES`; `at_unix_ms` set by the
  host when forwarding (or writing its own); `image` is the picture it carries, if any (`ChatImage`).
  The protocol allows an empty `text`; the session only accepts it next to a picture.
  - `within_limits()`: name, text and picture within their limits.
  - `history_within_limits(&[ChatEntry])`: at most `CHAT_HISTORY_MAX` entries, each within limits.
- `chat_text_within_limits(&str)`: text within `CHAT_TEXT_MAX_BYTES` and `CHAT_TEXT_MAX_CHARS`.
- Invariant (tested): the largest entry and the largest history fit their caps, and the largest
  `ChatHistory` fits in one framed control message.

## control::message

`ControlMessage`, re-exported from `control`. Variant order is the `postcard` wire index: new
variants are appended only (`GamepadRumble` after `HandoffCancel`, `VideoPaused` after
`GamepadRumble`, `GamepadStatus` after `VideoPaused`; tested).

| Variant | Direction | Fields / semantics |
|---|---|---|
| `Hello(Hello)` | first message of the control stream | |
| `Feedback(Feedback)` | receiver report | |
| `Nack` | missing source objects of a group | `track`, `group`, `missing` (source object indices; empty = whole group) |
| `KeyframeRequest` | intra frame request after losing `group` | `group` |
| `Ping` | clock measurement | `t`: send time in µs of the sender's clock |
| `Pong` | answer to `Ping` | `t` (from the Ping), `t_recv` (Ping reception in µs of the responder's clock) |
| `TargetBitrate` | sender's applied bitrate (informative) | `kbps` |
| `ProbeResult` | receiver -> sender: what arrived of a probe train (`Track::Probe`). The sender sends the train faster than it expects the path to pass; the spacing between first and last received datagrams is set by the bottleneck (packet train dispersion), so `bytes / span_us` is what the path delivers, measured, not assumed. Fewer received than sent also measures burst loss | `train` (the `group` of its headers), `sent` (`object_count` per header), `received`, `bytes` (headers included), `span_us` (first to last arrival, receiver clock) |
| `Bye` | orderly close | |
| `FrameTiming` | sender -> receiver: sender stage timestamps of an already sent frame, in µs of the sender clock (the one answering `Ping`), so the receiver can place them on its clock and show the full latency breakdown. Times only; content is encrypted elsewhere; the relay forwards blindly | `track`, `group`, `captured_us`, `encoded_us`, `encrypted_us` (end of SFrame), `sent_us` (last datagram out) |
| `Capabilities(Capabilities)` | guest -> host right after `Hello` | |
| `CodecSelected` | host -> guest: video codec from now on (next frame of that codec is intra); repeated on change | `codec`, `width`, `height`, `fps`, `chroma`, `color` (with PQ the stream is 10-bit) |
| `Cursor` | host -> guest: cursor position in frame pixels | `x`, `y`, `visible`, `shape_id` (matches `CursorShape`) |
| `CursorShape` | host -> guest: cursor image, once per shape | `shape_id`, `width`, `height` (<= `CURSOR_MAX_SIDE`), `hotspot_x`, `hotspot_y`, `rgba` (`width × height` non-premultiplied RGBA, row by row) |
| `InputPermissions` | host -> guest: allowed input (window captures only that); on connect and change | `keyboard_mouse`, `gamepad_slot` (assigned slot, from 1) |
| `HostFrameSize` | host -> guest: captured frame size for absolute mode | `width`, `height` |
| `InputReport` | host -> guest, every second while input arrives: input latency measured on host (`received − sent` with synced clock), applied and dropped events | `samples`, `p50_us`, `p95_us`, `applied` (cumulative), `dropped` (by permissions, pause or age; cumulative), `queue_p50_us` (capture -> send on guest, per packet), `network_p50_us` (send -> received), `inject_p50_us` (received -> injected), `repaired` (sequence gaps reconciled with state; cumulative) |
| `AudioConfig` | host -> guest: audio track format (`Audio` or `Voice`), on connect and change | `track`, `sample_rate` (48000), `channels` (2 game, 1 voice), `frame_ms` (10 or 20), `bitrate` (Opus, bit/s) |
| `VoicePermission` | host -> guest: may speak (without it the host drops its voice and does not forward others') | `allowed` |
| `VoiceState` | who speaks: guest -> host with `guest` = 0 (host sets real id); host -> guests with speaker id (0 = host) | `guest`, `speaking` |
| `GamepadMode` | host -> guest: pad of its slot goes raw (guest sends HID reports, `PadData::Report`) or converted (Xbox events); sent on its `PadData::Device` and on change | `slot`, `raw` |
| `GamepadOutput` | host -> guest: output report for its raw pad (rumble, lights) as requested by the host driver: always with the report number first (0 if the descriptor does not use them), as written to `hidraw` or with `hidapi`. At most `hid::MAX_REPORT_BYTES`; the guest fits it to the size its descriptor declares (`HidSummary::fit_output`) | `slot`, `data` |
| `Members` | host -> guests: who is in the room (host included), on every join/leave; each decides whom to hear; changes nothing on host | `members` (<= `MEMBERS_MAX`) |
| `Chat(SealedChat)` | guest -> host with its own `ChatEntry` (host ignores author and time claims); host -> guests with the ordered message, author and time (also to the author) | |
| `ChatHistory(SealedChat)` | host -> joining (or rejoining) guest: last `CHAT_HISTORY_MAX` messages re-sealed with the current epoch; plaintext is a list of `ChatEntry`; replaces what the guest had | |
| `ChatClear(SealedChat)` | host -> guests: chat cleared for everyone (empty plaintext; sealed so nobody but the host can request it) | |
| `Sharing` | host -> guest: shares something (screen, window, game) or room is voice/chat only (`false`: opened without sharing or host stopped); on connect and change | `active` |
| `HandoffOffer` | host -> guest: offers to pass the host role (guest opens a new room everybody moves to) | |
| `HandoffReply` | guest -> host: answer to `HandoffOffer` | `code` (new room code, `signal::is_valid_room_code`; `None` = declined) |
| `MoveToRoom` | host -> guests: host role passes on, join its room; also to the new host, confirming its reply arrived and it may leave | `code`, `host_name` (<= `MEMBER_NAME_MAX` bytes) |
| `HandoffCancel` | host -> guest: withdraws the offer (cancelled, or an unexpected reply arrived); if the guest opened its room, it closes it | |
| `GamepadRumble` | host -> guest: what the game asks of both motors of its slot pad when not raw over HID (converted, and wired Xbox, which on host are an Xbox 360 pad of uinput or of the Windows driver). It is a state, not an effect: valid until the next, `0, 0` stops them. Guest applies it to its physical pad | `slot`, `strong` (low-frequency motor, 0..65535), `weak` (high-frequency, 0..65535) |
| `VideoPaused` | guest -> host: turned video off (`true`) or back on. Off: host sends it no video (no FEC, repairs, probes), does not count it for rate or codec choice, drops its input; audio, voice, chat and control unchanged. On: host sends an intra frame immediately. Each room starts with video on (no need to send on connect) | `paused` |
| `GamepadStatus` | host -> guest: state of its slot pad on the host machine; sent when the slot is given, on answering each declaration and on change; without it a pad the host could not create stays mute without the guest knowing why | `slot`, `state` (`PadState`), `note` (the wire text of the `PadNote` why it is converted to Xbox 360 if declared raw, <= `PAD_REASON_MAX` bytes; `None` = as declared or raw not requested; the guest reads it back with `PadNote::of`) |

`GamepadRumble`, `VideoPaused` and `GamepadStatus` go only by stream: they are states that must not
be lost (`0, 0` stopping motors included).
