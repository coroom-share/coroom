# coroom-proto: relay, relay::frame

## relay

Forwarding relay frames (no IO). The relay does not terminate QUIC: host and each guest run their peer connection (`coroom-p2p/1`) end to end and the relay only copies UDP packets between them, like a TURN server (RFC 8656). Frames share the server UDP socket with QUIC and are told apart by the first byte: every QUIC packet has the fixed bit `0x40` set (RFC 9000 §17; both ends disable greasing, RFC 9287) and every relay frame starts with `0b00xx_xxxx`.

Binding: each peer **binds** with the token the signalling gave it without ever sending it: `Frame::Allocate` with the token id; the relay replies with a cookie tied to the source address (`Frame::Challenge`, proving the peer receives at that address); the peer signs it with the token (`Frame::Bind`); the relay confirms with the peer number and its own signature (`Frame::Bound`). Once bound, each QUIC packet travels in a `Frame::Data` with the destination peer (towards the relay) or source peer (from the relay): five extra bytes.

| `kind` | Byte | Frame |
|---|---|---|
| `ALLOCATE` | 0x20 | cookie request |
| `CHALLENGE` | 0x21 | cookie |
| `BIND` | 0x22 | signed binding |
| `BOUND` | 0x23 | binding accepted |
| `ERROR` | 0x24 | error |
| `DATA` | 0x30 | QUIC packet between peers |
| `REFRESH` | 0x31 | keep binding alive |
| `REFRESHED` | 0x32 | reply to `REFRESH` |

- Constants: `TOKEN_ID_LEN` 16, `COOKIE_LEN` 16, `MAC_LEN` 16, `DATA_HEADER` 5 (kind + peer), `ALLOCATE_LEN` = 1 + 2 + `TOKEN_ID_LEN` + `COOKIE_LEN`: Allocate is padded so the request is never smaller than the Challenge reply — the relay never amplifies; a shorter Allocate is rejected.
- `is_relay_frame(packet)`: first byte has its two top bits clear.
- `data_header(peer)`, `data_peer(frame)` (peer of a Data frame, rest unchecked), `set_data_peer(frame, peer)` (rewrite in place; the relay does this when forwarding).
- `bind_message(token_id, cookie)` = `"coroom relay bind" ‖ token_id ‖ cookie`: what the peer signs in `Bind`.
- `bound_message(cookie, peer, lifetime_s)` = `"coroom relay bound" ‖ cookie ‖ peer (u32 BE) ‖ lifetime_s (u16 BE)`: what the relay signs in `Bound`.

## relay::frame

- `ErrorCode`: Version (1, protocol version mismatch), UnknownToken (2, unknown or revoked), BadSignature (3, expired cookie or wrong signature), NotBound (4, address not bound), Quota (5, room exhausted its monthly quota), Other(u8) (from a later version).
- `Frame<'a>`:
  - `Allocate { version, token_id }` (peer → relay): `kind ‖ version (u16 BE) ‖ token_id ‖ zero padding (COOKIE_LEN)`.
  - `Challenge { token_id, cookie }` (relay → peer): cookie for `token_id` at the request's source address.
  - `Bind { version, token_id, cookie, mac }` (peer → relay): cookie signed with the token.
  - `Bound { cookie, peer, lifetime_s, mac }` (relay → peer): bound as `peer` within the room; `lifetime_s` = idle seconds before the relay drops the binding; the mac proves the reply comes from the token's relay.
  - `Error(ErrorCode)` (relay → peer): `kind ‖ code`.
  - `Data { peer, packet }`: towards the relay `peer` is the destination, from the relay the source.
  - `Refresh` (peer → relay, keep bound without data), `Refreshed` (reply).
  - `parse(bytes)` → `None` if not a frame or truncated. `encode_into(out)` appends; `encode()` returns a new `Vec`.
