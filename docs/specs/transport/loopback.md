# coroom-transport: fec, lossy, loopback

## fec

RaptorQ FEC (RFC 6330, crate `raptorq`) for one media group.

- Each group is a single source block of `K` symbols of `T` bytes (`T` = payload of one datagram).
  The sender zero-pads to `K × T` and generates `R` repair symbols; the receiver combines them with
  whichever source objects arrive.
- Repair ESIs start at `K` (`raptorq` pads internally up to `K'`), so the header repair index `r`
  maps to ESI `K + r`.
- OTI: transfer length `K × T`, symbol size `T` (must fit `u16`), 1 source block, 1 sub-block,
  alignment 1. Source block number is always 0.

| Item | Description |
|---|---|
| `MAX_SOURCE_SYMBOLS = 56_403` | Max source symbols per block (RFC 6330 `K'_max`). |
| `encode_repairs(data, symbol_size, repairs) -> Option<Vec<Vec<u8>>>` | `repairs` repair symbols of `data` (`len == symbols × symbol_size`). `None` when `repairs == 0`, `symbol_size == 0`, `data.len()` is not a multiple of `symbol_size`, symbols is 0 or > max, or `symbol_size > u16::MAX`. |
| `GroupDecoder` | Incremental decoder of one group. `Debug` shows `symbols` and `symbol_size` only. |
| `GroupDecoder::new(symbols, symbol_size) -> Option<Self>` | `None` when the block is invalid for RaptorQ (same limits). |
| `GroupDecoder::symbol_size()` | Symbol size of this block. |
| `GroupDecoder::push(sources, repairs) -> Option<Vec<u8>>` | Adds `(index, bytes)` source and repair symbols; returns the block (`symbols × symbol_size` bytes) once it can be rebuilt. Symbols of the wrong size and source indices `>= symbols` are ignored (never panics). |

## lossy

`UdpLossy`: in-process UDP proxy with loss, delay, jitter and an optional bottleneck. Feature
`test-util` only. It replaces `tc netem` for in-process tests. It forwards datagrams from a client
to `target` and replies from `target` to the last client seen, applying in both directions:

- uniform random loss with probability `loss`;
- delay `delay ± jitter` (uniform; like netem, it can reorder);
- optionally a `rate_bps` link with a FIFO queue that drops whatever would wait longer than
  `queue_limit` (to measure how much queue each congestion controller adds).

| Item | Description |
|---|---|
| `LossyConfig { loss, delay, jitter, rate_bps, queue_limit, seed, outages }` | Simulated link: loss probability (0..1), base delay per direction, max delay variation (±), link capacity in bit/s per direction (`None` = unlimited), max queue of the limited link before dropping, PRNG seed, periodic outages. |
| `Outages { period, length }` | Every `period` (from proxy start) everything is lost for `length`, both ways (a Wi-Fi drop, a VPN tunnel renegotiating). |
| `Outages::active(elapsed)` | Whether `elapsed` since start falls inside an outage. The first period never has an outage, so both ends can connect. |
| `PROFILES = ["lan", "good", "medium", "bad", "bottleneck"]` | Network matrix profiles, same names and values as `tools/netem.sh` (shared with that script and `apps/desktop/tests/matrix/main.rs`). |
| `LossyConfig::profile(name)` | Profile by name with the `tools/netem.sh` values; delay is per direction. `lan`: 1 ms. `good`: 0.5 %, 15 ± 3 ms. `medium`: 2 %, 30 ± 10 ms. `bad`: 5 %, 60 ± 20 ms. `bottleneck`: 10 ms, 8 Mbit/s. All: 200 ms queue limit, seed `0x5EED_C0DE`, no outages. Like netem with jitter, the proxy reorders datagrams whose drawn delay overtakes earlier ones; in `bad` this already exceeds the 1 % reordering of the netem profile. `None` for unknown names. |
| `LossyConfig::contract()` | Reference test conditions: 2 % loss, 10 ± 5 ms, no rate limit, 200 ms queue, seed `0x5EED_C0DE`. |
| `LossyStats::{forwarded, dropped, queue_drops}` | Datagrams forwarded; dropped on purpose (loss or outage); dropped by the limited link queue. |
| `UdpLossy::start(target, config)` | Binds an ephemeral loopback port of the same family as `target` and spawns the proxy task. |
| `UdpLossy::set_extra_delay_to_client(delay)` | Adds `delay` to every datagram that enters the proxy from `target` from now on, until set again (zero removes it): a queue that builds in one direction in the middle of a session, while the replies travel as before. Datagrams already delayed keep their delay, so the ones that follow a removal overtake them. |
| `UdpLossy::set_cut(cut)` | While `true`, every datagram is dropped both ways (counted in `dropped`), as during an outage: a test cuts the link at the moments it chooses, after both ends connected. |
| `UdpLossy::addr()` / `stats()` | Address the client must connect to; counters. Dropping the proxy aborts its task. |

### lossy::link

- PRNG: deterministic xorshift64* (no randomness crate needed to simulate loss). The seed is mixed
  with SplitMix64 first: with small seeds the first xorshift outputs are correlated and produce
  loss bursts at the start. `next_f64` uses the top 53 bits.
- Pending datagrams sit in a min-heap ordered by `(send time, sequence)`.
- Per-direction "link free at" instants (towards target, towards client) model serialization at
  `rate_bps`; a datagram whose start would be more than `queue_limit` away is dropped as a queue drop.

## loopback

Local UDP loop: fragmentation, reassembly and two sockets on `127.0.0.1`. Used to measure the full
pipeline without a real network. Each compressed frame is split into datagrams of at most
`ObjectHeader::MAX_PACKET` bytes with the v2 object header of `coroom_proto::media` (video track,
one group per frame); the receiver joins them with a `Reassembler` that drops incomplete frames as
soon as a later complete one arrives. No FEC and no NACK: the network path with repair and
deadlines is `crate::media`.

`frame_id` (the header `group`) is 32-bit and compared without wrapping arithmetic: at 60 fps it
lasts over two years of continuous session, and the producer resets it before that.

| Item | Description |
|---|---|
| `MAX_FRAMES_IN_FLIGHT = 8` | Max incomplete frames kept by the `Reassembler`. |
| `MAX_FRAME_LEN = u16::MAX × ObjectHeader::MAX_PAYLOAD` | Largest frame that fits a v2 header (`u16::MAX` objects). |
| `CompleteFrame { frame_id, keyframe, data }` | Complete compressed frame as it left the encoder: id carried in the header `group`, intra flag, reassembled bytes. |
| `LoopbackError::{Io, Proto, FrameTooLarge(len)}` | Socket error; datagram with an invalid header; frame larger than `MAX_FRAME_LEN`. `Display`: "local UDP socket error: …", "invalid datagram: …", "frame of N bytes, the maximum is M bytes". `source()` exposes the io/proto cause. |
| `UdpLoopback::new() -> (UdpSender, UdpReceiver)` | Two UDP sockets on `127.0.0.1` with ephemeral ports, connected to each other. |
| `UdpSender::send_frame(frame_id, keyframe, data)` | Fragments and sends a frame; returns after sending the last datagram. `local_addr()`. |
| `UdpReceiver::recv_frame(timeout)` | Reads datagrams until a frame completes or `timeout` expires (`Ok(None)`). Datagrams with invalid headers are ignored: on the local loop they can only come from the connected sender, so they signal a bug that tests detect through drops. `dropped()`, `local_addr()`. |

### loopback::fragment

`Fragmenter` (unit struct), `TRACK = Track::Video`.
`Fragmenter::fragment(frame_id, keyframe, data)` returns the datagrams (header + payload,
≤ `ObjectHeader::MAX_PACKET` bytes). Every object but the last carries `ObjectHeader::MAX_PAYLOAD`
bytes; an empty frame yields a single object without payload. Flags: `KEYFRAME` on every object of
an intra frame, `LAST_OBJECT` on the last one. `payload_len` fits `u16` because
`payload.len() <= MAX_PAYLOAD < u16::MAX`. Errors with `FrameTooLarge` above `MAX_FRAME_LEN`.

### loopback::reassembler

`Reassembler` stores fragments per `frame_id`. On completing a frame it drops incomplete frames with
a lower `frame_id`; with more than `MAX_FRAMES_IN_FLIGHT` incomplete frames it drops the oldest.
Late fragments of a frame already delivered or dropped (below the `floor` id) are ignored without
error.

| Item | Description |
|---|---|
| `new()`, `dropped()`, `in_flight()` | Empty reassembler; frames dropped as incomplete since creation; incomplete frames kept. |
| `push(packet) -> Result<Option<CompleteFrame>, ProtoError>` | Delivers a datagram; returns the frame when this fragment completes it. Errors: header parse errors; `Inconsistent("the local loop carries only video source objects")` for repair objects or non-video tracks; `Inconsistent("the fragments of a frame do not match")` when object count or keyframe flag differ between fragments. |
