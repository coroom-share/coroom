# coroom-proto

## overview

coroom protocol: media headers and control messages. The crate does no IO and depends on no other
workspace crate (`docs/development/architecture.md` §5). It fixes:

- the protocol version (`PROTOCOL_VERSION`);
- the ALPN identifiers shared by the single UDP socket of the server and of the peers
  (`docs/development/architecture-network.md`);
- the v2 media header following the Media over QUIC model (`media::ObjectHeader`);
- the `postcard` control messages (`control`) and signalling messages (`signal`), length-framed by
  `codec`;
- the frames that open the transfer of a chat picture on its own stream (`blob`);
- the guest input events (`input`), the audio packet header (`audio`);
- the JSON types of the server account API (`api`, with `hex`);
- the update feed `latest.json` and SemVer versions (`update`, `docs/specs/proto/update.md`);
- the video stream geometry shared by capture, encoder and session (`video::fit`).

Items carry no doc comments: documentation lives in this spec.

### `PROTOCOL_VERSION: u16 = 25`

Protocol version spoken by client and server. Published at the server's `GET /version`, bumped on
every incompatible change. History:

| v | Change |
|---|---|
| 2 | v2 object header, control and signalling |
| 3 | codec negotiation and cursor over control |
| 4 | guest input (`input`) and its control messages (`InputPermissions`, `HostFrameSize`, `InputReport`) |
| 5 | game audio and voice (`audio`, `AudioConfig`, `VoicePermission`, `VoiceState`) |
| 6 | accounts in signalling (`Auth` with session token and device key, user and name in `Joined`/`PeerJoined`, `Invite`, `Invited`, `Presence`, `QuotaExceeded`, `RelayDisabled`) |
| 7 | video format (colour space, chroma, depth in `CodecSelected`; 4:4:4 and HDR10 in `Capabilities`) |
| 8 | raw gamepads (`pads` in input packets and messages, `GamepadMode`, `GamepadOutput`) |
| 9 | room members with names (`Members`), so each one can mute whoever they want |
| 10 | link probe (`media::Track::Probe` and `ProbeResult`): the host starts bitrate at what the path delivers instead of a fixed figure |
| 11 | input fully by datagrams with full state in every packet (`input::InputState`, `queued_us`), stream only to declare pads, staged `InputReport` |
| 12 | room chat (`Chat`, `ChatHistory`, `ChatClear`), end-to-end encrypted with the MLS epoch chat key: the relay forwards without reading |
| 13 | input keepalive: guest repeats its state every `input::KEEPALIVE_PRESSED` while something is pressed (else every `input::KEEPALIVE_IDLE`); host releases whatever belongs to a guest silent for `input::STALE_AFTER` |
| 14 | rooms without sharing (`Sharing`): voice and chat only, or after "Stop sharing" |
| 16 | avatars (avatar version in `Joined`, `PeerJoined`, `control::Member`, and `Avatar` notice) and live friend request (`FriendRequested`), both after `Error`, which goes back to its old position |
| 17 | per-room relay limit in `RelayToken` (`max_kbps`), honoured by the host |
| 18 | rumble for converted and wired Xbox pads (`GamepadRumble`, after `HandoffCancel`) |
| 19 | forwarding relay (`relay`): it no longer terminates QUIC; the peer connection goes end to end through it (no `Alpn::Relay`, no token in `Hello`) |
| 20 | text without physical key in input (`input::InputEvent::Text`, after `ReleaseAll`) |
| 21 | whether the guest can host (`control::Capabilities::can_host`); device of someone joining with an account already in the room (`SignalMessage::PeerJoined`); own rooms open on other devices (`SignalMessage::OwnRooms`, last) |
| 22 | `RelayToken` without address: the relay listens on the same UDP socket as signalling, so each client binds to the address it already used to reach the server |
| 23 | guest video off (`ControlMessage::VideoPaused`, last): host sends it no video, does not count it for rate or codec, ignores its input |
| 24 | guest pad status on the host machine (`ControlMessage::GamepadStatus`, last): created, paused, or not created and why |
| 25 | pictures in room chat: a chat entry may carry one (`control::ChatEntry::image`, `control::ChatImage`), which travels sealed with its own key on a stream of its own (`blob`) |

### `Alpn`

ALPN identifiers (RFC 7301) used by the QUIC socket to demultiplex connections.

| Variant | Bytes | Meaning |
|---|---|---|
| `Http3` | `h3` | HTTP/3: REST API, admin and WebTransport signalling sessions |
| `P2p` | `coroom-p2p/1` | peer-to-peer QUIC v1 (direct or through the forwarding relay, `relay`) |

- `ALL: [Alpn; 2]`: every ALPN known by this protocol version; identifiers never collide.
- `as_str()`, `as_bytes()`: identifier as text / as bytes, as it travels in the TLS `ClientHello`.
- `from_bytes(&[u8]) -> Option<Alpn>`: ALPN matching the bytes negotiated in TLS.
- Invariant: every name is 1..=255 bytes (RFC 7301).

## Modules

- [hex](proto/hex.md): `hex`
- [video](proto/video.md): `video`
- [api](proto/api.md): `api`, `api::account`, `api::friends`, `api::admin`
- [signal](proto/signal.md): `signal`, `signal::message`
- [control](proto/control.md): `control`, `control::video`, `control::peer`, `control::chat`, `control::message`
- [control-2](proto/control-2.md): `control::datagram`
- [chat-image](proto/chat-image.md): `control::chat::image`, `blob`
- [input](proto/input.md): `input`, `input::event`, `input::pad`, `input::state`, `input::state::diff`, `input::error`, `input::packet`, `input::wire`
- [hid](proto/hid.md): `hid`, `hid::parse`
- [media](proto/media.md): `media`, `media::error`
- [relay](proto/relay.md): `relay`, `relay::frame`
- [codec](proto/codec.md): `codec`
- [audio](proto/audio.md): `audio`
- [tests](proto/tests.md): `tests`
