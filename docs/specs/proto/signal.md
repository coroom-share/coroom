# coroom-proto: signal, signal::message

## signal

Signalling messages between clients and server, `postcard`-encoded.

- They travel length-framed (`crate::codec`) on the bidirectional stream of the WebTransport
  session `/signal`.
- The client's first message is always `SignalMessage::Auth` with its account's session token and
  its device public key (accepted only if linked to the token's user) or, on a server in dev mode,
  the `COROOM_DEV_TOKEN`. The server answers with `Observed` or with `Error`.
- With accounts, the identity in `CreateRoom` and `JoinRoom` must be the authenticated device's;
  the server adds user, display name and avatar version to `PeerJoined` and `Joined`, distributes
  friends' presence (`Presence`, and `Avatar` when one changes avatar) and room invitations
  (`Invite` -> `Invited`, friends only), and warns with `QuotaExceeded` or `RelayDisabled` when the
  room has no relay.
- Each session of an account is told which rooms the account has open (`OwnRooms`), to join one's
  own room from another device; the host is told the device of someone joining with an account
  already in the room (`PeerJoined::device`).
- The server routes `Mls` and `Candidates` without interpreting them and fills `from_peer` with the
  sending peer (the client's value is ignored).

| Item | Value / meaning |
|---|---|
| `PeerId = u32` | peer id inside a room; the host is always `HOST_PEER_ID` |
| `UserId = u64` | server user id; `0` is the anonymous dev-mode user |
| `HOST_PEER_ID` | 0 |
| `ROOM_CODE_LEN` | 6 |
| `ROOM_CODE_ALPHABET` | `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`: uppercase and digits without ambiguous `0`, `O`, `1`, `I` (32 symbols, 5 bits per char) |
| `is_valid_room_code(&str)` | whether the code has the shape of a room code (not whether the room exists) |

### `ErrorCode`

Signalling error code; `Display` gives an English description.

| Variant | Meaning | Display |
|---|---|---|
| `Unauthorized` | missing initial `Auth` or invalid token | unauthorized |
| `ProtocolVersion` | client protocol version differs from server | incompatible protocol version |
| `RoomNotFound` | no room with that code | the room does not exist |
| `RoomFull` | room already has max guests | the room is full |
| `RoomClosed` | room closed (host left) | the room has been closed |
| `PeerNotFound` | recipient not in room | the peer is not in the room |
| `Kicked` | host kicked this peer | the host kicked you out |
| `NotFriend` | can only invite a friend | you are not friends |
| `UserOffline` | user not connected to signalling | the user is not connected |
| `BadRequest` | message makes no sense in current session state | invalid request |
| `Internal` | internal server error | internal server error |

### `Activity`

What a connected user is doing, for the friends list: `Idle` (default; connected, no room),
`Hosting` (has a room open as host), `Playing` (in someone else's room). `ALL` lists the three (for
tests and screenshots).

## signal::message

`SignalMessage` and `OwnRoom`, re-exported from `signal`.

Wire compatibility: postcard encodes the variant by position. `Auth` (index 0) and `Error` (index
22) never move, so client and server of different versions can at least understand
`Error { code: ProtocolVersion }`; new variants go at the end. (Test:
`Error{ProtocolVersion,"x"}` encodes as `[22, 1, 1, b'x']`.)

| Variant | Direction | Fields / semantics |
|---|---|---|
| `Auth` | client -> server, first message | `protocol_version` (client's `PROTOCOL_VERSION`), `token` (session token from `POST /api/v1/auth/login/complete`, or dev token), `device_pk` (Ed25519 device identity key; must be the one linked to the token) |
| `CreateRoom` | client -> server: create a room as host | `identity_pk`, `name` (visible room name) |
| `RoomCreated` | server -> host | `code` (`ROOM_CODE_LEN` chars of `ROOM_CODE_ALPHABET`) |
| `JoinRoom` | client -> server: join as guest | `code`, `identity_pk`, `key_package` (serialized MLS `KeyPackage`, opaque to server) |
| `Joined` | server -> guest | `room_id` (internal), `host_pk`, `your_peer_id`, `host_user`, `host_name`, `host_avatar` (`api::avatar_version`, `None` = none) |
| `PeerJoined` | server -> host: a guest joined | `peer_id`, `identity_pk`, `key_package`, `user`, `name`, `avatar`, `device` (device name, only if its account is already in the room - host's or another guest's - to tell the two rows apart) |
| `PeerLeft` | server -> members | `peer_id` |
| `Candidates` | forwarded to `to_peer` for NAT traversal | `from_peer` (filled by server), `to_peer`, `addrs` (UDP addresses of the sender's media `Endpoint`) |
| `Observed` | server -> client | `addr`: source address of the signalling session as the server sees it (reflexive candidate) |
| `Mls` | opaque MLS message (commit, welcome, application) forwarded by server | `from_peer` (filled by server), `to_peer` (`None` = all other members), `payload` |
| `RelayToken` | server -> client: relay credential | `token` (secret used to bind to the relay via `relay::Frame::Allocate` and `Bind`; never sent as is, only its id and signatures), `max_kbps` (relay limit per guest and direction, `COROOM_RELAY_MAX_KBPS`, `0` = unlimited; excess is dropped so the host does not aim above it) |
| `Kick` | host -> server: kick a guest (closes its signalling and relay) | `peer_id` |
| `Invite` | client -> server: invite an online friend to room `code` (sender must be host) | `to_user`, `code` |
| `Invited` | server -> client: a friend invites you | `from_user`, `from_name`, `code` |
| `Presence` | server -> client: friend connected/disconnected (one per online friend after auth) | `user`, `online` |
| `Activity` | server -> client: what an online friend is doing (after auth, one per friend not simply idle; then on every change) | `user`, `activity` |
| `JoinRequest` | client -> server: ask to join a friend's open room; host gets `JoinRequested`, answers with `Invite` or `JoinDecline` | `to_user` |
| `JoinRequested` | server -> host | `from_user`, `from_name` |
| `JoinDecline` | host -> server: refuse | `to_user` |
| `JoinDeclined` | server -> requester: host refuses for now | `from_user`, `from_name` |
| `QuotaExceeded` | server -> room members: host exhausted monthly relay quota; room continues direct only (sent instead of `RelayToken` or when cutting the relay) | `message` (text to display) |
| `RelayDisabled` | server -> room members: server has no relay (`COROOM_RELAY_ENABLED=false`); sent instead of `RelayToken` | - |
| `Error` | after auth and kick errors the server closes the session | `code`, `message` |
| `Avatar` | server -> client: a friend, a room mate or another own session changed or removed (`None`) avatar | `user`, `avatar` |
| `FriendRequested` | server -> client: someone just sent a friend request (`POST /friends/requests`); friends list is re-fetched via API | `from_user`, `from_name` |
| `OwnRooms` | server -> each session of an account: rooms the account hosts from its other devices (on auth, even if none, and on every open/close; the session's own hosted room excluded); one tap to join one's own room from another device | `rooms` (oldest to newest) |

`OwnRoom`: `code`, `device` (name of the hosting device).
