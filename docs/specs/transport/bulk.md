# coroom-transport: bulk, quic::blob

## bulk

Pacing of a bulk transfer (a chat picture) that shares a path with live media. The connection's
congestion controller is sized for media (`rate::MediaController` follows the video target), so it
would let a file of megabytes leave in one burst and the game stream would pay for it in queueing
delay and loss. `BulkPacer` releases the bytes of the transfer little by little, at a rate that
yields to media: it grows while the path stays clean and backs off as soon as the path shows loss
or queueing, whoever caused it. No IO and no clock of its own: the caller passes the instants.

| Constant | Value | Meaning |
|---|---|---|
| `BULK_START_KBPS` | 2 000 | rate of a new pacer |
| `BULK_FLOOR_KBPS` | 500 | the rate never backs off below this (or below the ceiling, if that is lower) |
| `BULK_CEILING_KBPS` | 20 000 | ceiling of a new pacer and the most any caller sets |
| `BULK_STEP` | 100 ms | the rate changes at most once per step |
| `BULK_GROWTH` | 1.25 | factor of a clean step |
| `BULK_BACKOFF` | 0.6 | factor of a step with loss or delay |
| `BULK_RTT_MARGIN` | 20 ms | a round trip counts as delayed above `base + max(margin, base / 4)` |
| `BULK_BASE_WINDOW` | 5 s | the base round trip is the lowest of the current and the previous window, so a path that became slower for good stops looking delayed after at most two windows |
| `BULK_BURST` | 20 ms | most credit kept: what the rate sends in this time (never less than one chunk) |
| `BULK_MIN_CHUNK` | 1200 | bytes: least credit worth a write, so the transfer is not cut into tiny packets |

- `PathSample { rtt, lost_packets }`: what the pacer looks at; `lost_packets` is the connection's
  running total (a step counts as lossy when it grew since the previous step).
- `BulkPacer::new(now)`: at `BULK_START_KBPS` with ceiling `BULK_CEILING_KBPS` and no credit.
  - `rate_kbps()`, `ceiling_kbps()`, `floor_kbps()` (`min(BULK_FLOOR_KBPS, ceiling)`), `base_rtt()`.
  - `set_ceiling_kbps(kbps)`: at least 1; applies at once (the rate is clamped to it) and lowers
    the floor with it. The session sets it from what video is using (`docs/specs/session/chat-images.md`).
  - `observe(now, sample)`: tracks the base round trip on every call and steps the rate at most
    once per `BULK_STEP`. The first sample never counts as lossy: it sets the loss count the next
    ones are compared with.
  - `take(now, wanted) -> usize`: refills the credit for the time elapsed (capped at the burst) and
    grants up to `wanted` bytes of it; `0` while the credit is below `min(wanted, BULK_MIN_CHUNK)`,
    so the last bytes of a transfer leave even if they are fewer than a chunk.
  - `delay(wanted)`: how long until `take` would grant something (zero if it already would, never
    below 1 ms otherwise).

## quic::blob

Blob streams of a `PeerConnection`: bidirectional streams of type `STREAM_BLOB` (0x03), one per
transfer, apart from the control stream so that megabytes of picture never hold a control message
back. The format inside is `coroom_proto::blob` (`docs/specs/proto/chat-image.md`). They work the
same through the relay, which forwards the peers' QUIC packets.

- `BLOB_PRIORITY` = −1: stream priority of both halves, below control and input (0): with data
  waiting on several streams, quinn serves the others first. QUIC sends datagram frames before
  stream frames, so media goes ahead of a transfer in every packet.
- `BLOB_READ_CHUNK` = 64 KiB: `read_blob` reads, and grows its buffer, in pieces of this size.
- `open_blob()` (guest): opens the stream, sets its priority and writes the type byte.
  `accept_blob()` (host): the next blob stream of this connection (`Closed` when the connection
  ends). The router keeps at most 8 streams nobody has taken yet and refuses the rest at once
  (stops and resets them with code 2) instead of piling them up or blocking other stream types.
- `is_closed()`: the connection has a close reason. `path_sample()`: its `PathSample` right now.
- `write_blob_frame(send, message)` / `read_blob_frame(recv)`: one length-framed message; a body
  above `BLOB_FRAME_MAX` is refused at its prefix, before reading it.
- `write_paced(conn, send, data, pacer, progress)`: writes `data` as the pacer allows: before each
  write it feeds the pacer the connection's `path_sample()`, takes what it grants and sleeps
  `delay` when it grants nothing. `progress(sent)` runs after every write. The pacer is shared
  (`Mutex`): every transfer of a connection in one direction goes through the same one, so several
  at once share its rate instead of adding up.
- `read_blob(recv, len, stall, progress)`: reads exactly `len` bytes; fails with
  `Timeout("blob")` if `stall` passes without a full piece arriving (a sender that stops sending
  does not hold the receiver forever), and with `Closed` if the stream ends early. Memory grows
  with what arrived, not with what was announced. `progress(received)` runs after every piece.

Tests (`tests/quic/blob.rs`, `bulk/tests.rs`): a blob goes up in several paced writes and comes
back on its own streams, and an unknown one is refused; a paced write takes at least the time its
ceiling implies; streams nobody takes are refused instead of piling up; the rate grows, backs off,
follows a path that became slower, obeys the ceiling and releases bytes in small bursts, the last
ones included.
