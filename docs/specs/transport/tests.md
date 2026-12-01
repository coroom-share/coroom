# coroom-transport: tests, Tests

## tests

- `tests/common` (shared helpers, module of each integration binary): `TIMEOUT` (20 s, only reached if something is broken), `localhost()` (`127.0.0.1:0`: tests do not depend on the system having IPv6), `Peer`/`peer`, `hello`, `connected_pair(options, via)` (host = QUIC server, guest = client, guest arrives through `via` if given: a proxy in front of the host), `Run`, `frame_payload`, `transmit` / `transmit_with` (send `frames` frames of `size` bytes at `fps` from host to guest and return what arrived with each frame's latency since its send started; host control task routes Feedback/Nack/Ping to the sender and counts KeyframeRequest; guest control task feeds Pong to the receiver clock; reception continues until the last frame or 2 s after everything was sent, waiting for a slow sender on a loaded runner instead of cutting reception), `percentile`.
- `tests/netem.rs`: real `tc netem` on `lo` (2 % loss, 10 ± 5 ms); skipped if not active (`sudo tools/netem.sh apply`, `cargo test -p coroom-transport -- netem`, `sudo tools/netem.sh clear`). Without netem the same lossy path is tested in process with `UdpLossy` (`tests/media`). Functional check: at least one frame; timing checks (`timing_assert!`): ≥294 of 300 frames, no gap over 100 ms.
- `tests/platform_injection.rs`: what the platform provides when the system does not let it be read (Android): the default route and trust roots. Separate binary because it changes process-global state.
- `tests/api.rs`, `tests/download.rs`, `tests/signal.rs`, `tests/socket.rs`, `tests/relay.rs`: the former inline tests that use only the public API. `tests/download.rs` runs a minimal HTTP/1.1-over-TLS server: `/a` redirects to `/b`, and `/b` serves the body honouring `Range` only when enabled.

## Tests

- Unit (private items): `quic/tests.rs` (relayed MTU ceiling, blocking datagram reader),
  `tls/tests.rs` (identity key, admitted set), `connect/tests.rs` (address ranges),
  `eyeballs/tests.rs` (interleave, silent/failed attempts with paused time, winners file and
  preference), `webtransport/tests.rs` (varints, settings).
- Integration: `tests/quic/` (binary `quic`: raw keys, ALPN, control stream, datagrams per track,
  rejections, MTU ceiling), `tests/connect/` (binary `connect`: simultaneous open, unreachable,
  candidate order, relay reasons), `tests/tls.rs` (suite order, SPKI round trip), `tests/spike.rs`
  (binary `spike`, nextest group `realtime`, ignored measurement: media controller versus BBR through
  `UdpLossy`, 600 frames at 60 fps, 20 KB per frame (about 9.8 Mbit/s) plus a 100 KB keyframe every
  second; reports queueing latency above the path base delay; run with
  `cargo test --release -p coroom-transport --test spike -- --ignored --nocapture`).

## tests (crates/transport/tests/media/)

Binary id stays `media` (nextest group `transport-media`, one thread). `main.rs` includes
`../common/mod.rs`. Real-time tests share a `SERIAL` tokio mutex so with `cargo test` they do not
steal CPU or socket buffer from each other (on the 2-core Windows runner objects were lost with no
network in between); under nextest each test is its own process and the group serialises them.
Speed-dependent thresholds use `coroom_testkit::timing_assert!`; functional minimums use `assert!`.

- `every_frame_arrives_without_loss`: 120 frames of 20 KB at 60 fps on localhost. A process stall
  may cost a frame (up to the last) but not half of them or the end: ≥ half arrive and the last
  group is ≥ FRAMES − 3; in order; payloads intact. Timing: last frame, ≤ 1 dropped (a stall longer
  than the receiver deadline — 1.5 intervals plus NACKs — the 2-core Windows runner sometimes stops
  80 ms), max gap < 100 ms.
- `nack_repairs_five_percent_loss_at_a_five_millisecond_rtt`: the field conditions of a relayed
  guest: `UdpLossy` with 5 % loss and 2.5 ± 0.5 ms each way, 60 fps, 20 KB frames (~10 Mbit/s),
  300 frames. Payloads intact, ≥ 50 % delivered, something repaired by `Nack`, and more `surplus`
  than `late` objects (the trailing repairs of frames already whole). Timing: at most 0.5 % of the
  groups lost. Measured over 4 runs of 600 frames: 1 group lost in total (a ~40 ms outage that
  also took the retransmission), FEC completes ~520 groups, `Nack` ~10, ~3 400 surplus objects.
- `fec_and_nack_survive_loss_and_jitter`: through `UdpLossy` contract (2 % loss, 10 ± 5 ms); proxy
  dropped something; payloads intact; ≥ 50 % delivered (without recovering anything 2 % over ~18
  datagrams/frame still delivers ~70 %); something recovered by FEC or NACK. Timing: ≥ 98 %,
  max gap ≤ 100 ms.
- `tiny_and_huge_frames_round_trip`: sizes 1, 2, 1180, 1181, 200 000, 4 at 10 fps (receiver waits
  150 ms per frame); the 200 KB keyframe (group 4, the large-fragmentation case) always arrives;
  at most one may be lost to a stall.
- `a_shared_sender_follows_the_slowest_receiver`: relay fan-out; target is the slowest receiver's;
  FEC follows the lossy one; forgetting it lets the next rule.
- `a_measured_queue_stops_stalling_the_link_once_nothing_measures_it`: a `Feedback` measuring a
  400 ms path queue stalls the link; the reports that follow carry no delay sample (no video
  leaves a stalled link) and the link must stop being stalled, not before the queue could drain
  below `STALE_QUEUE`. Before the ageing of the measurement it never did. Timing: within 500 ms.
- `eighty_megabits_flow_at_lan_and_internet_rtt`: 80 Mbit/s (60 × 166 KB frames for 1 s) through a
  lossless proxy at ~1 ms and ~30 ms RTT; with the old `target × RTT × 2` window and 64 KB floor a
  delayed ACK held a LAN at ~17 Mbit/s. Timing: ≥ 97 % delivered, ≥ 70 Mbit/s (elapsed includes the
  final wait), p95 < 60 ms + 4 × one-way.
- `the_pacing_follows_the_probe_above_the_bitrate_cap`: a train at `probe_pace_kbps` (100 Mbit/s
  for 10 Mbit/s max) measured on loopback: target capped at the max but pacing at 70 % of the
  measurement with keyframe headroom; lowering the max lowers the target while the probe keeps
  ruling the pace; raising it does not raise the target at once.
- Unit-style tests on the public API (`probe`, `pacing`, `receiver*`): probe train reporting and
  timeout, single-datagram probe, full train spans ≥ 5 ms, gain ≥ 9.5 and < 10.5, pacing math
  (reference cases: 1080p60 and 720p30 at 10 Mbit/s clip to the share at 12.5 Mbit/s — 5 ms and
  10 ms — but not at 70 Mbit/s; a 400 KB keyframe at 120 fps / 20 Mbit/s takes two intervals instead
  of the old 4 ms), in-order delivery, resync, clamped intervals, NACK timing and second NACK, 240 fps
  hole without panic, quiet-spell tail NACK, bursts longer than the placeholders do not stall the
  track, paced groups are not NACKed while arriving, whole lost groups requested, feedback counters,
  garbage, repair ratio, a single keyframe request per loss burst (a lost keyframe re-requests).
- Sibling unit tests (private items): `media::tests` (interval never zero), `media::probe::tests`
  (burst-drained train rejected, fast train clamped, `span_for`), `media::timer::tests`
  (`TimerLag`), `media::repair::tests` (FEC floor), `media::clock::tests` (offset stable under relay
  jitter: step ≤ slew × 1.04 + 1 µs per second, within 5 ms of truth; follows a 50 ppm drift within
  `OFFSET_WINDOW` s), `media::reassembly::tests` (FEC recovery and late-arrival loss accounting,
  video waits for the resend at long RTT and `nack_wait`, jitter-late originals not counted lost,
  hostile groups bounded — `docs/development/security.md` M-1).
