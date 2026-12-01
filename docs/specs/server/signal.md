# coroom-server: signal, signal::state, signal::inner, signal::deliver, signal::hub, signal::presence, signal::requests, signal::create, signal::join, signal::members, signal::authenticate, signal::dispatch

## signal

Signalling: in-memory rooms over the WebTransport session `/signal`, bound to accounts.

Flow:
- The client opens the session (extended `CONNECT` with `:protocol = webtransport`), opens one
  bidirectional stream and sends `Auth` with its session token and its device public key. The server
  looks the token up by its SHA-256 and requires the token's device to be that key. In development
  mode (`COROOM_DEV_TOKEN`) it also accepts that token, without an account.
- The server answers `Observed` with the source address of the QUIC connection (it leaves from the
  same socket as the client's media), then the presence of the user's connected friends (`Presence`,
  plus `Activity` when not idle) and `OwnRooms`, and then serves `CreateRoom`, `JoinRoom`,
  `Candidates`, `Mls`, `Kick`, `Invite`, `JoinRequest`, `JoinDecline`.
- `Mls` and `Candidates` are forwarded without being interpreted. Each peer gets a `RelayToken`
  (or `QuotaExceeded` / `RelayDisabled` when the room has no relay).
- With accounts, the identity of `CreateRoom` and `JoinRoom` must be the authenticated device's key,
  so each member's MLS credential is a key bound to its account.
- Rooms live in memory while the host is connected; host and guests are users (`PeerJoined` and
  `Joined` carry user id, display name and avatar version).

Constants:

| Name | Value | Meaning |
|---|---|---|
| `SIGNAL_PATH` (pub) | `/signal` | WebTransport session path |
| `AUTH_TIMEOUT` | 10 s | max wait for the initial `Auth` |
| `SESSION_QUEUE` | 256 | queued messages per session; a client that does not read is disconnected |
| `MAX_ROOM_NAME` | 64 chars | room name limit |
| `DEV_NAME` | `development` | display and device name of development-mode sessions |
| `MAX_SIGNAL_MESSAGE` (pub) | 256 KiB | max body of a signalling message (see below) |
| `MAX_JOIN_FAILURES` (pub) | 10 | room codes that do not exist admitted per account (or per session without accounts) in `JOIN_FAILURE_WINDOW` |
| `JOIN_FAILURE_WINDOW` (pub) | 60 s | window of `MAX_JOIN_FAILURES` |
| `JOIN_REQUEST_EVERY` | 5 s | the same person cannot ask to join the same host more often |
| `JOIN_REQUEST_TTL` | 60 s | life of an unanswered join request: same as the app shows, so "Not now" still has someone to answer even if others asked meanwhile |
| `QUOTA_MESSAGE` (pub) | text | text of `QuotaExceeded` |
| `RELAY_DISABLED_MESSAGE` (pub) | text | text of `RelayDisabled` in notices |

Rationale:
- `MAX_SIGNAL_MESSAGE`: the largest thing that travels is the MLS `Welcome` with the room tree
  (7.5 KB with 32 guests, test `the_largest_signalling_messages_fit`) and the signed X-Wing key
  (1 281 B). 256 KiB leaves margin and bounds to 64 MiB what can sit in the queue of a session
  that does not read (`docs/development/security.md`, finding S-2).
- `MAX_JOIN_FAILURES`: with 30 bits per code, guessing one is out of reach (`docs/development/security.md`,
  finding S-3). The limit is per account, so opening another session does not reset it, and a
  correct code keeps failing while the penalty lasts.

Public types:
- `HubConfig { dev_token, max_guests, relay_enabled }`: development token (accepted in addition to
  accounts), max guests per room, whether the server has a relay. `HubConfig::new(max_guests)`:
  test configuration, no dev token, relay on.
- `RoomSummary { id, guests, relay }`: an active room without identifying it; `id` is internal
  (to cross it with the relay counters).
- `Hub`: rooms and signalling sessions (re-exported from `signal::hub`).

Private helpers: `Reply = Result<Vec<SignalMessage>, (ErrorCode, String)>` (messages for the
requester, or a rejection sent as `SignalMessage::Error`); `error`, `rejected`, `no_room`,
`poisoned` (`Internal`, "poisoned state"); `random_code` (room code from `ROOM_CODE_ALPHABET`,
`None` without system randomness).

## signal::state

- `Account { user, name, avatar, device_pk, device }`: who is behind a session. `user` is `None`
  in development mode; `avatar` is the avatar version (`None`: none); `device_pk` is the
  authenticated device key (`None` in development mode: not checked); `device` is the device name
  from its registration (`DEV_NAME` in development mode). `user_id()` maps to the wire id (0 when
  none).
- `Member { session, identity_pk, account }`; `Room { code, host, guests, next_peer, relay }`;
  `Room::members()` iterates host then guests.
- `RelayState`: `Available`, `Disabled`, `Quota` (whether the room has a relay and, if not, why).
- `Left { last, changed }`: what changes when a session closes: the user if it was their last
  session (announce "offline"), and users whose activity changed (left a room or the room closed).
- `Session { tx, close, member, account }`; `Session::close()` fires the close signal once.
- `FailureKey`: who failed room codes are counted against (`User` or `Session`).
- `HubInner`: sessions, rooms, codes, online sets, join failures, last join request per
  (requester, host), counters.

## signal::inner

`HubInner` queries:
- `is_online(user)`, `sessions_of(user)`.
- `activity_of(user)`: `Hosting` if host of any room, else `Playing` if guest in one, else `Idle`.
- `hosted_room(user)`: the room the user hosts; with several devices, the newest one (the last
  opened), so join requests always go to the same room.
- `own_rooms(user, session)`: rooms the user has open, oldest to newest, without the one hosted by
  `session` (`SignalMessage::OwnRooms`).
- `recent_failures(key, now)` drops failures outside the window and counts the rest;
  `note_failure` records one (keeps at most `MAX_JOIN_FAILURES`).

## signal::deliver

- `deliver(session, message)`: sends without waiting; if the session queue is full, closes it.
- `deliver_user(user, message)`: to all sessions of the user; returns how many.
- `deliver_own_rooms(user)`: tells each session of the user which rooms the account has open on
  its other devices (on opening or closing one).

## signal::hub

`Hub` public API:
- `new(config, relay)`: signalling without accounts (development token only) issuing tokens of
  `relay`. `with_accounts(config, relay, db, quota)`: accounts in `db`, relay quota `quota`.
- `rooms()`: open rooms. `room_summaries()`: open rooms without identifying them.
- `friend_requested(to, from, from_name)`: notifies `to`'s sessions of a friend request.
- `is_online(user)`: whether the user has any signalling session open. `activity(user)`: what the
  user is doing now (for `GET /friends`).
- `disconnect_user(user)`: closes all sessions of the user (account disabled or password
  changed), sending `Unauthorized` first.
- `quota_cut(room)`: the room lost its relay because of the quota: marks it and sends
  `QuotaExceeded` to its members. `watch_quota(cuts)`: serves relay quota cuts until the channel
  closes.
- `avatar_order`: serialises avatar notices (`avatar_changed`).
Private: `register` (new session; returns its id and whether it is the user's first),
`session_account`, `friend_ids`.

## signal::presence

- `announce_activity(user)`: tells connected friends what the user does now, recomputed under the
  lock like `announce`, so the last notice is always the real state. Without open sessions nothing
  is announced: `Presence` covers that.
- `announce(user, friends, online)`: presence to friends. The caller decides `online` under the
  lock but announces after waiting on the database (friends); meanwhile another session of the same
  user may have entered or left (the lobby hands over to the host's room). So the state is checked
  again under the lock that also covers delivery: a stale notice is dropped and the last one that
  reaches friends is always the real state.
- `avatar_changed(user)` (pub): the user changed or removed their avatar. Their sessions and the
  rooms they are in record it (for later `Joined` and `PeerJoined`), and `Avatar` goes to connected
  friends, their other sessions and anyone sharing a room with them (friend or not). The version is
  read from the database in order (`avatar_order`): two quick changes always announce the last.

## signal::requests

- `join_request(session, to_user)`: asks to join the room the friend has open; delivered to the
  host as `JoinRequested`. Needs an account; not to oneself; only friends (`NotFriend`); one every
  `JOIN_REQUEST_EVERY`; `RoomNotFound` if the friend hosts nothing. Old requests expire after
  `JOIN_REQUEST_TTL`.
- `join_decline(session, to_user)`: the host does not let the user in; only answers someone who
  asked and is still waiting (the app shows it for the same time); sends `JoinDeclined`.
- `invite(session, to_user, code)`: only the room's host, only to friends; `UserOffline` when the
  friend has no session.
- Database errors map to `Internal` "database error".

## signal::create

- `relay_message(state, grant)`: what a peer receives about its room's relay: `RelayToken` (token
  plus `max_kbps`), `RelayDisabled` or `QuotaExceeded`.
- `check_identity(account, identity_pk)`: with an account, the identity must be the signed-in
  device key (`BadRequest`).
- `create_room(session, identity_pk, name)`: name ≤ `MAX_ROOM_NAME`; relay state from config and
  the host user's quota (loaded first); not already in a room; unique random code; host is
  `HOST_PEER_ID`, guests start at `HOST_PEER_ID + 1`; notifies the account's other sessions
  (`OwnRooms`); returns `RoomCreated` and the relay message.

## signal::join

`join_room(session, code, identity_pk, key_package)`: code is trimmed and uppercased; invalid code
→ `RoomNotFound`; identity check; not already in a room; join failure rate limit (see `signal`);
`RoomFull` at `max_guests`. The same account from another device gets `device` set in
`PeerJoined` so the host can tell the rows apart. The host gets `PeerJoined`; the guest gets
`Joined` and its relay message (charged to the host user).

## signal::members

- `targets`: destination sessions of a message from the session's peer in its room (`None` = all
  others); `BadRequest` to oneself, `PeerNotFound`, `RoomClosed`.
- `forward(session, message)`: rewrites `from_peer` of `Candidates`/`Mls` to the sender and
  delivers; anything else is `BadRequest`.
- `kick(session, peer)`: only the host; removes the guest, sends it `Kicked`, closes its session,
  revokes its relay token; returns `PeerLeft` and the kicked user (its activity changes).
- `leave(session)`: the session ended: leaves its room; if host, closes the room (guests get
  `RoomClosed`, relay room closed, own rooms re-announced); if guest, host gets `PeerLeft` and the
  relay token is revoked.

## signal::authenticate

`authenticate(message)`: checks `Auth` and returns the account or the error to send.
`Unauthorized` if the first message is not `Auth`; `ProtocolVersion` on mismatch; dev token
(compared in constant time) gives a development account; without a database any other token is
rejected; unknown/expired session, disabled account, token of another device, or web-interface
token (no device) are `Unauthorized`; database error is `Internal`. On success the device is
touched.

## signal::dispatch

`handle(session, message)`: routes client messages; after a successful `CreateRoom`/`JoinRoom`
announces the session user's activity, after `Kick` the kicked user's; `Auth` again is
`BadRequest`; anything else is "message not valid for the server".
