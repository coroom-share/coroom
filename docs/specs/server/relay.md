# coroom-server: relay, relay::server, relay::state, relay::bucket, relay::binding, relay::forward, relay::hook

## relay

Forwarding relay (`coroom_transport::proto::relay`).

- The relay does **not terminate QUIC**: host and each guest run their peer connection end to end
  (TLS with their identities) and the relay only copies their UDP packets between them, like a TURN
  server (RFC 8656). It decrypts and re-encrypts nothing and does not even see media headers: on a
  slow path or a CPU without hardware crypto, the per-packet cost is receiving and sending it.
- Frames share the server UDP socket with HTTP/3: `Relay` is that socket's hook (`SegmentHook`)
  and handles each frame in the receiving task, without going through `quinn`.
- **Binding**: each peer binds with the token signalling gave it, without sending it: `Allocate`
  with its identifier, a cookie tied to the source address (`Challenge`, stateless: proves the peer
  receives there), the cookie signed with the token (`Bind`) and the confirmation signed by the
  relay (`Bound`, with the peer id). The relay forgets the binding after `BINDING_LIFETIME` without
  traffic.
- **Forwarding**: a `Data` from a bound address is rewritten with the source peer and sent to the
  destination peer's address. Only between the host and guests of the same room (never between
  guests nor outside): it is not an open relay. Batches to the same destination go out together
  with GSO.
- **Accounting and quotas**: each token is bound to the room, the peer and the room's **host user**
  (`Grant::host_user`); bytes forwarded for the room are charged to that user (`Quota`) and, if the
  monthly quota is exhausted, the relay drops the room and tells signalling
  (`Relay::set_exceeded_sender`). `COROOM_RELAY_MAX_KBPS` limits what the host sends to each guest
  and what each guest sends to the host with a token bucket (excess is dropped and counted); the
  limit travels in the `RelayToken` so the host does not aim above it.

Constants: `COOKIE_EPOCH` 30 s (a cookie is valid in its epoch and the next); `SWEEP_INTERVAL`
10 s (expired bindings sweep); `BUCKET_HEADROOM` 1.05 and `BUCKET_EXTRA_KBPS` 512 (each
direction's bucket margin over `COROOM_RELAY_MAX_KBPS`: the limit is for video with its repair,
which the host respects, and audio, voice, control and QUIC/relay headers travel the same path);
`MAX_BATCH_BYTES` 64 000 (GSO batch cap).

Public types:
- `Token = [u8; 32]`: opaque relay token.
- `Grant { room, peer, role, identity_pk, host_user }`: credential signalling issues for a peer;
  `host_user` is the room's host user the bytes are charged to (`None` in development mode).
- `RoomCounters { bytes, dropped }`: bytes forwarded and packets dropped by the room limit
  (`relay_dropped` in the admin status). Each time `dropped` reaches a power of two the relay logs
  `relay dropped datagrams over the per-guest rate limit` (warn, room, count, limit): a few lines
  per room however long it lasts, enough to tell a policed stream from a lossy network.

## relay::server

`Relay` public API:
- `new()`: empty relay without quotas or per-guest limit. `with_limits(quota, max_kbps)`: charges
  bytes to `quota`, limits each guest to `max_kbps` (`0` = no limit). `disabled(quota)`:
  `COROOM_RELAY_ENABLED=false`, the socket inspects no frame.
- The cookie key is random on each start; without system randomness there are no tokens (`grant`
  fails) and nothing binds.
- `max_kbps()`, `set_exceeded_sender(sender)` (where to send the room id when a room is cut by the
  quota), `counters()` (per active room), `grant(grant)` (issues a token; `None` without
  randomness), `revoke_peer(room, peer)` (removes a peer's tokens and drops its binding: nothing
  it sends or is sent passes), `close_room(room)` (removes all tokens and bindings of a room),
  `total_bytes()` (since start, all rooms), `room_bytes()` (per active room, unidentified, sorted
  descending), `bound_peers()`.

## relay::state

`Binding { grant, local, last, downlink, uplink }`: `local` is the local address it arrives at (the
source of what is forwarded to it); `downlink` limits what the host sends it (guests only),
`uplink` what it sends. `Batch`: packets for the same destination for one GSO send; `closed` when
the last one is shorter than `segment` (nothing fits after it). `RelayInner`: grants by token id,
bindings by canonical address, address of each bound peer, room counters, bytes not yet charged
per room, the batch. `unbind`, `sweep` (expires bindings, forgets counters of rooms without
grants), `close_room`.

## relay::bucket

Token bucket per guest direction: rate `(kbps × 1.05 + 512) × 125` B/s, burst half a second (an
intra frame fits) and at least 64 KiB. `allow(bytes, now)`.

## relay::binding

`cookie(from, token_id, epoch)` = MAC(secret, address ‖ token id ‖ epoch). `allocate`: version
check (`Version`), unknown token (`UnknownToken`), else `Challenge`. `bind`: cookie must match
this or the previous epoch and the signature `bind_mac(token, token_id, cookie)`
(`BadSignature`); the same peer from another address (another port after a network change, or a
second attempt): the last one wins; replies `Bound` with `bound_mac`. `refresh`: `Refreshed` or
`NotBound`. `current_cookie` (feature `fuzzing`): the cookie valid now, for the fuzzer harness
that cannot read the reply.

## relay::forward

`forward(io, from, frame)`: forwards a `Data` of a bound `from` to its destination; `false` if not
bound. Only host ↔ guest of the same room; buckets applied; counters and uncharged bytes updated;
batched for GSO. `send_batch`. `charge_pending`: charges forwarded bytes to the quota and cuts the
rooms that exhaust it.

## relay::hook

`SegmentHook for Relay`: `inspects` = enabled; `segment` routes relay frames (`Data` fast path,
`Allocate`, `Bind`, `Refresh`), leaves the rest to QUIC; `flush` sends the batch and charges.
