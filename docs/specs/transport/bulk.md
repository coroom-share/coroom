# coroom-transport: bulk, quic::blob

## bulk

Pacing of a bulk transfer (a chat picture) that shares a path with live media. The connection's
congestion controller is sized for media (`rate::MediaController` follows the video target), so it
would let a file of megabytes leave in one burst and the game stream would pay for it in queueing
delay and loss. `BulkPacer` releases the bytes of the transfer little by little, at a rate that
yields to media: it grows while the path stays clean and backs off as soon as the path shows loss
or queueing, whoever caused it, or as soon as its caller says the path is pressed. No IO and no
clock of its own: the caller passes the instants.

| Constant | Value | Meaning |
|---|---|---|
| `BULK_START_KBPS` | 1 000 | rate of a new pacer and the most a transfer starts at after a rest: low enough for a slow uplink to take without a queue, and eight clean steps from 5 000 |
| `BULK_FLOOR_KBPS` | 100 | the rate never backs off below this (or below the ceiling, if that is lower); a transfer that slow still ends (the largest picture in about eleven minutes) and takes next to nothing from a link that has nothing to spare |
| `BULK_CEILING_KBPS` | 20 000 | ceiling of a new pacer and the most any caller sets |
| `BULK_STEP` | 100 ms | the rate changes at most once per step |
| `BULK_GROWTH` | 1.25 | factor of a clean step in which the rate was used |
| `BULK_BACKOFF` | 0.6 | factor of a step with loss or delay |
| `BULK_RTT_MARGIN` | 10 ms | a round trip counts as delayed above `base + margin`, on a short path and on a long one: the queue at which video cuts its own rate (`rate::QUEUE_THRESHOLD`), so the transfer is not the last to yield, and a peer that makes its round trip look longer gains no margin |
| `BULK_BASE_WINDOW` | 5 s | the base round trip is the lowest of the current and the previous window, so a path that became slower for good stops looking delayed after at most two windows |
| `BULK_BURST` | 20 ms | most credit kept: what the rate sends in this time (never less than one chunk) |
| `BULK_IDLE` | 1 s | with nothing asked of the pacer for this long, the next transfer starts over: at most `BULK_START_KBPS`, and what was lost meanwhile is not counted against it |
| `BULK_BUSY_SHARE` | 0.5 | a clean step raises the rate only if at least this share of what the rate allowed was taken since the previous step: a rate nobody used was not tried on the path |
| `BULK_MIN_CHUNK` | 1200 | bytes: least credit worth a write, so the transfer is not cut into tiny packets |

- `PathSample { rtt, lost_packets }`: what the pacer looks at; `lost_packets` is the connection's
  running total (a step counts as lossy when it grew since the previous step).
- `BulkPacer::new(now)`: at `BULK_START_KBPS` with ceiling `BULK_CEILING_KBPS` and no credit.
  - `rate_kbps()`, `ceiling_kbps()`, `floor_kbps()` (`min(BULK_FLOOR_KBPS, ceiling)`), `base_rtt()`.
  - `set_ceiling_kbps(kbps)`: at least 1; applies at once (the rate is clamped to it) and lowers
    the floor with it. The session sets it from what video is using (`docs/specs/session/chat-images.md`).
  - `set_pressed(pressed)`: while pressed, every step backs off whatever the samples say. The host
    presses the pacer while the video controller of that guest measures a queue, which it sees
    sooner and more exactly than a round trip does.
  - `observe(now, sample)`: tracks the base round trip on every call and steps the rate at most
    once per `BULK_STEP`. The first sample of a transfer (of the pacer, or after `BULK_IDLE`
    without a `take`) changes nothing: it starts the step and sets the loss count the next ones
    are compared with. A step backs off on loss, delay or pressure; otherwise it grows if the
    rate was used (`BULK_BUSY_SHARE`) and stays if it was not.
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
- `BLOB_READ_CHUNK` = 64 KiB: `read_blob` reads in pieces of this size.
- `open_blob()` (guest): opens the stream, sets its priority and writes the type byte.
  `accept_blob()` (host): the next blob stream of this connection (`Closed` as soon as the
  connection ends, whatever else is still waiting to be routed). The router keeps at most 8 streams nobody has taken yet and refuses the rest at once
  (stops and resets them with code 2) instead of piling them up or blocking other stream types.
- `is_closed()`: the connection has a close reason. `path_sample()`: its `PathSample` right now.
- `write_blob_frame(send, message, stall)` / `read_blob_frame(recv)`: one length-framed message;
  a body above `BLOB_FRAME_MAX` is refused at its prefix, before reading it, and a frame the peer
  does not take within `stall` fails with `Timeout("blob")`.
- `write_paced(conn, send, data, pacer, stall, progress)`: writes `data` as the pacer allows: before
  each write it feeds the pacer the connection's `path_sample()`, takes what it grants and sleeps
  `delay` when it grants nothing. A write that the peer does not take within `stall` fails with
  `Timeout("blob")` (a receiver that stops reading does not hold the sender, its stream and the
  bytes forever). `progress(sent)` runs after every write. The pacer is shared
  (`Mutex`): every transfer of a connection in one direction goes through the same one, so several
  at once share its rate instead of adding up.
- `read_blob(recv, len, stall, progress)`: reads exactly `len` bytes; fails with
  `Timeout("blob")` if `stall` passes without a full piece arriving (a sender that stops sending
  does not hold the receiver forever), and with `Closed` if the stream ends early. Memory grows
  with what arrived, not with what was announced, and what it returns holds no more than `len`. `progress(received)` runs after every piece.

Tests (`tests/quic/blob.rs`, `tests/quic/blob_limits.rs`, `bulk/tests.rs`): a blob goes up in
several paced writes and comes back on its own streams, and an unknown one is refused; a paced
write takes at least the time its ceiling implies and gives up on a peer that stops reading; a blob
is read in pieces, and a sender that stalls or ends early fails the read; streams nobody takes are
refused instead of piling up; the rate grows while it is used, backs off (also while pressed, and
with the same margin on a long path), goes back to the start after a rest, follows a path that
became slower, obeys the ceiling and releases bytes in small bursts, the last ones included.
