# coroom-transport: media

## media

Media over QUIC datagrams: objects with RaptorQ FEC, pacing, NACK and a per-group deadline.
Module root; all public items below are re-exported here (`coroom_transport::media::*`), the
submodules are private.

Sender summary ([`MediaSender`]): each frame (already SFrame-encrypted by the session) gets a
4-byte length prefix (to trim padding after FEC reconstruction), is split into source objects of at
most `max_packet − 16` bytes, and gets RaptorQ repair symbols at `repair_ratio` (0 % without loss,
linear up to 30 % at loss ≥ 5 %, updated on every `Feedback`; 10 % until the first one, when loss is
still unknown). Everything leaves paced (see `media::pacing`). The source objects of the last
`HISTORY_GROUPS` groups are kept to answer `Nack`s; large resends leave at the same pace.

Receiver summary ([`MediaReceiver`]): reassembles per track and group with FEC; group deadline is
1.5 intervals from its first object; at half deadline, if objects that FEC cannot cover are missing,
sends `Nack`. If the deadline expires without recovering the group it is dropped, loss is recorded
and a keyframe is requested (`KeyframeRequest`; every video group is a reference). Delivers each
track's groups **in order**.

Documented deviation from the initial design: after a `Nack` the group's deadline is extended to
`Nack time + 1.5 × RTT + 5 ms` (at most 4 intervals from the first object) and, if the resend does
not arrive within `1.25 × RTT`, a second `Nack` is sent. With the fixed 1.5-interval deadline the
resend could never arrive in time once RTT exceeds half an interval (8 ms at 60 fps); the "never more
than 100 ms without a frame" gate still holds (4 intervals at 60 fps = 67 ms). For video, the max
wait after a `Nack` grows with RTT when 4 intervals are not enough (3 RTT + 1 interval, ≤ 400 ms):
dropping a video frame costs a keyframe request, which takes an RTT and is the largest frame, so
waiting for the resend freezes less.

The interval is the configured one (60 fps by default) until the session sets a track's own interval
with `MediaReceiver::set_track_interval` (the guest does it with the fps of `CodecSelected`). With a
30 fps host and the 60 fps interval, the 67 ms max deadline left every link above ~45 ms RTT without
resend (found by the network matrix).

Clock: the receiver sends `Ping` every second; with the `Pong`s it estimates RTT and offset and
expresses each group's arrival in the sender's clock; the sender subtracts its send time and gets
the OWD samples for `crate::rate::RateController`.

| Item | Value / behaviour |
|---|---|
| `LENGTH_PREFIX` | 4: big-endian u32 length prefix of each frame inside its group |
| `HISTORY_GROUPS` | 16: groups the sender keeps to answer `Nack`s |
| `FEEDBACK_INTERVAL` | 50 ms: receiver `Feedback` period |
| `PING_INTERVAL` | 1 s: receiver `Ping` period |
| `STALE_QUEUE` | 150 ms: queueing (QUIC datagram queue at target bitrate, or path queue from the limiting receiver's feedback) beyond which the link counts as stalled (Wi-Fi cut, VPN renegotiating): anything queued behind would arrive late, when the guest no longer wants it, and delay the keyframe that fixes it |
| `DEFAULT_SOURCE` | 0: receiver id used by `on_feedback`/`handle_control` (the only one on a direct connection) |
| default frame interval | 16 667 µs (60 fps) for both sender and receiver configs |

- `audio_datagram(track, seq, epoch_hint, payload) -> Option<Bytes>`: datagram of one audio object:
  single-object media header (`group` = `seq`) plus the payload (the sender's SFrame packet). No FEC
  and no `Nack` history: audio redundancy is Opus's. `None` if the payload exceeds
  `ObjectHeader::MAX_PAYLOAD`. Sent with `PeerConnection::send_datagram`.
- private `datagram(header, payload)`: header bytes followed by payload.
- private `interval_us(interval)`: interval in µs, at least 1 (a zero interval would disable pacing).

## media::frame

- `CompleteFrame { track, group, keyframe, payload, first_arrival, received_at }`: reassembled
  frame; `payload` is exactly what the sender passed to `send_frame`; `first_arrival` is the arrival
  of the group's first object (reassembly lasts until `received_at`, when it completed).
- `ReceiverStats`: counters. `delivered` groups; `dropped` groups (deadline expired);
  `recovered_fec` / `recovered_nack` groups completed thanks to FEC / a `Nack`; `nacks` and
  `keyframe_requests` sent; `received_bytes` / `received_objects` of valid datagrams (source and
  repair); `lost_objects` source objects that did not arrive over the network; `invalid` datagrams
  (malformed or inconsistent); `late` objects (their group was dropped: they came too late to
  help); `surplus` objects (their group was already whole: repairs after the last source, sources
  after FEC completed it). Before the split both were `late`: at 5 % loss and 5 ms RTT a run
  of 600 frames counted ~3 400 "late" objects with no group dropped, the 100–1 300 per window of
  the field report.

## media::limits

Receiver deadlines and memory bounds.

| Item | Value / behaviour |
|---|---|
| `MAX_VIDEO_NACK_WAIT` | 400 ms: max wait of a video group with `Nack` when RTT does not fit in 4 intervals |
| `MIN_TRACK_INTERVAL` | 4 167 µs (240 fps): shortest track interval accepted from the sender |
| `MAX_TRACK_INTERVAL` | 66 667 µs (15 fps): longest accepted; with 4 intervals of max deadline no group waits more than 267 ms |
| `MAX_OPEN_GROUPS` | 64 open (unresolved) groups per track. With the max deadline (4 intervals, or `MAX_VIDEO_NACK_WAIT` for video with high RTT) and the 8 placeholders, a legitimate sender stays at ~56 at 120 fps (the protocol's max); above that, datagrams of new groups are dropped as invalid. Security: `docs/development/security.md` finding M-1 (without this bound a malicious peer or relay opened 1024 groups of 65 535 objects with one datagram each and reserved ~1.5 GB) |
| `MAX_PENDING_OBJECTS` | 2^17 pending source objects across all open groups (each reserves its slot when the group becomes known). 131 072 × 1 184 B ≈ 150 MB in flight, more than 20 4K keyframes at 60 Mbit/s; an empty slot costs 24 B |
| `DEADLINE_INTERVALS` (private) | 1.5: group deadline in frame intervals; first `Nack` at half of it |
| `MAX_DEADLINE_INTERVALS` (private) | 4.0: max deadline after a `Nack` |
| `MAX_NACKS` (private) | 2 per group (the second if the resend was also lost) |
| `RESET_DISTANCE` (private) | 1024 groups ahead of the expected one reset the track |
| `MAX_PLACEHOLDERS` (private) | 8: max empty groups created to detect wholly lost groups |
| `RECENT_GROUPS` (private) | 8 resolved groups remembered to count late arrivals (more than any reordering with tens of ms of jitter) |
| `MAX_OWD_SAMPLES` (private) | 64 pending OWD samples per feedback |

- `nack_wait(track, interval, rtt)`: max deadline of a nacked group from its first object:
  4 intervals and, for video, the resend time if longer (3 RTT + 1 interval, up to
  `MAX_VIDEO_NACK_WAIT`: covers the second `Nack`, sent 1.25 RTT after the first, and its resend
  with jitter). Audio does not wait: PLC hides the frame.
- `keyframe_hold(interval, rtt)`: `max(2 RTT + 4 intervals, 50 ms)`; after a `KeyframeRequest`, no
  other is sent for losing a normal frame for this long (time for the requested keyframe to arrive:
  round trip, its 2-interval pacing and margin). When several consecutive groups were lost (a burst
  that does not fit the socket buffer), each requested its own keyframe and the host sent them back
  to back, each with its own burst. A lost keyframe always triggers a new request.

## media::repair

| Item | Value |
|---|---|
| `INITIAL_REPAIR_RATIO` | 0.10 until the first `Feedback` (loss unknown) |
| `MAX_REPAIR_RATIO` | 0.30, reached at loss ≥ 5 % (`FULL_REPAIR_LOSS`, private) |
| `FEC_FLOOR_RTT_INTERVALS` | 2.0: guest RTT, in frame intervals, above which every video group of `FEC_FLOOR_MIN_OBJECTS` or more objects carries at least one repair symbol even with a clean loss window. With long RTT an isolated loss without FEC costs a `Nack` round trip and, since groups are delivered in order, holds back all following ones (55 ms RTT at 60 fps: four frames). The symbol is deducted from the encoder budget (`MediaSender::encoder_target_kbps`). RTT is the guest connection's, end to end also through the relay |
| `FEC_FLOOR_MIN_OBJECTS` | 4: with fewer objects one symbol would exceed `MAX_REPAIR_RATIO` of the group (one alone, 100 %) |

- `repair_ratio_for_loss(loss)`: `MAX_REPAIR_RATIO × clamp(loss / 0.05, 0, 1)`.
- `floor_repairs(count, repairs, floor)` (private): repair symbols for a video group of `count`
  objects: `repairs` from the loss ratio and, with the floor active, at least one if
  `count ≥ FEC_FLOOR_MIN_OBJECTS` (capped at `count`).

## media::probe

Link probe: trains of padding datagrams on `Track::Probe`.

| Item | Value / rationale |
|---|---|
| `PROBE_PACKETS` | 64 datagrams per train: 64 × 1200 B ≈ 77 KB, enough for the dispersion to be set by the path bottleneck, not the jitter of a couple of packets (a train lasts ≥ ~6 ms at `PROBE_MAX_PACE_KBPS`, several timer resolutions), and few enough not to queue more than ~60 ms on a 10 Mbit/s link before video exists (62 ms to drain, 6 ms to send ⇒ ~55 ms of queue) |
| `CHECK_PROBE_PACKETS` | 16: periodic ceiling-check train (`MediaSender::probe_due`); it rides on top of video and above a limiter each lost datagram can take a video one with it; telling whether a pace passes without loss needs fewer than measuring it |
| `PROBE_TRAINS` | 4 trains sent to each receiver on connect, `PROBE_SPACING` apart, in a pace ladder; the best counts (cross traffic can only make a train measure low) |
| `PROBE_POLL` | 250 ms: how often to check whether a receiver wants a periodic probe |
| `PROBE_SPACING` | 100 ms between two trains |
| `PROBE_MAX_PACE_KBPS` | 100 000: max pace of a train and ceiling of the pacing pace. A train measures "at least this" (dispersion only measures bottlenecks below the send pace), so pacing never relies on more than a train proved; also bounds bursts at the other end (if the OS does not grant the requested 8 MB socket buffer and leaves Windows' default 64 KB, at 100 Mbit/s it fills if the reader stalls 5 ms) |
| `PROBE_PACE_GAIN` | 10: trains leave at `k` × the user's max bitrate. Pacing uses `PROBE_START_SHARE` (0.7) of the measurement and dispersion only measures up to the send pace, so with trains at the user max (old behaviour) an average frame at that max (max / fps) spread over 1 / 0.7 = 1.4 intervals and `FRAME_PACING_SHARE` (0.3) always clipped it: 5 ms at 60 fps, 10 ms at 30 fps, whether the link was 10 Mbit/s or 1 Gbit/s. With trains at `k` × max, the frame spreads over `1 / (0.7 k)` of the interval; to land at half the share (0.15 interval: 2.5 ms at 60 fps, 5 ms at 30 fps) needs `k ≥ 1 / (0.7 × 0.15) = 9.5` (a test checks it). Not always sent at `PROBE_MAX_PACE_KBPS` because a bottleneck that drops instead of queueing (ISP limiter with a small bucket, 4G) lets part of the train through at the send dispersion and over-measures; bounding the train to `k` × max bounds that error and the subsequent pacing bursts to `0.7 k` × max. With the 1080p60 reference max (10 Mbit/s), `k = 10` is exactly the ceiling; below (720p, 4–6 Mbit/s) trains and bursts stay proportional. The queue a train leaves on a link at exactly the max barely depends on `k` (55 ms at 10 Mbit/s with k = 10, 46 ms with k = 4), within what `PROBE_PACKETS` allows |
| `PROBE_PACE_TOLERANCE` | 2.0: a train measuring more than this multiple of its send pace did not measure the path (datagrams waited in a receiver queue and came out at once, or the receiver clock is wrong). Between the send pace and this multiple the measurement is clamped to the send pace (dispersion cannot be below the send dispersion; the excess is timer jitter) |
| `PROBE_TIMEOUT` | 500 ms from a train's first datagram until the receiver considers it finished (missing = lost) |
| `PROBE_PACES_REMEMBERED` (private) | 16 train send paces remembered by the sender to check results |
| `MAX_OPEN_PROBES` (private) | 8 trains open at once in the receiver |

- `startup_probe_paces(max_kbps) -> [u32; 4]`: startup ladder up to `probe_pace_kbps`: 1/8, 1/4,
  1/2, full (each ≥ 1). Low rungs pass cleanly through nearly any link and prove at least that; the
  first one that loses datagrams against a limiter tells how much passes, and the burst ceiling
  starts there (`RateController::on_probe`) before there is video to lose.
- `probe_pace_kbps(max_kbps)`: `max(max_kbps,1) × PROBE_PACE_GAIN`, at most
  `PROBE_MAX_PACE_KBPS` (never below the max itself since the gain ≥ 1). So dispersion measures
  bottlenecks above the user max, which is what pacing needs.
- `ProbeOutcome { train, sent, received, bytes, span }`: interpreted `ControlMessage::ProbeResult`;
  `span` is between the first and last received datagram.
  - `kbps()`: what the path delivered: bytes of all but the first (which marks the start instant)
    over `span`; `None` with fewer than two datagrams or zero span.
  - `lost()`: `sent − received` (saturating).
  - `checked_kbps(pace_kbps)`: `kbps()` checked against the train's send pace if known: above
    `PROBE_PACE_TOLERANCE` × pace → `None`; otherwise `min(kbps, pace)`. Unknown/zero pace → raw.
- `span_for(outcome, kbps)` (private): dispersion matching `kbps` for the outcome's bytes (inverse of
  `kbps()`); the outcome's own span if it already matches, or with < 2 datagrams or `kbps == 0`.

## media::pacing

How a frame is spread over time by the sender.

| Item | Value / rationale |
|---|---|
| `PACING_GAIN` | 1.25 × target bitrate: slightly above, so a frame somewhat larger than average is not delayed more than its send time |
| `FRAME_PACING_SHARE` | 0.3 of the frame interval max for a normal frame: the rest lets the send thread catch up if a frame came late, and the frame arrives no later than the link forces |
| `DEFAULT_KEYFRAME_PACING_INTERVALS` | 2.0 intervals for a keyframe (what the receiver tolerates): at most two frames wait behind it in the encoder channel |
| `DEFAULT_KEYFRAME_PACING_INTERVALS_MEASURED` | 1.0 interval for a keyframe when the link measured headroom |
| `KEYFRAME_HEADROOM` | 2.0: measured link pace must reach this × `gain × target` to use `keyframe_intervals_measured` |
| `KEYFRAME_PACING_INTERVALS` | 2: keyframe pacing intervals the **receiver** tolerates in its deadline (the sender may configure up to this) |
| `NACK_BURST` | 8 objects of a `Nack` resent at once; the rest at pacing pace |
| `CAPPED_INTERVALS` | 0.85: intervals a frame paced at the burst ceiling may occupy; never the whole interval so it ends before the next one even if a wait is late (otherwise delay accumulates frame by frame) |
| `CAPPED_KEYFRAME_INTERVALS` | `MAX_DEADLINE_INTERVALS − 1` = 3: a keyframe weighs tens of frames and past the ceiling the limiter drops it whole (and another is requested); better late, but never beyond what the receiver waits: one interval below its max deadline (with 8 intervals it gave up at 4, lost it whole, requested another, and video froze) |

Rationale for pacing at the measured link pace (not the user max): the frame is spread over what it
would take at the measured link pace — 1.25 × target or, if higher, 70 % of what the link probe or
the rate estimate measured, capped at `PROBE_MAX_PACE_KBPS` and **not** capped at the user's max
bitrate. That max is an average for the encoder, not the link capacity; capping the pace at it
stretched every frame of a link with headroom up to the share clip (5 ms at 60 fps, 10 ms at 30 fps
with 10 Mbit/s: two thirds of capture-to-present latency measured on LAN). Keyframe bound
rationale: the media congestion window (`rate.rs`, ≥ 2 s × target) does not bound bursts, so a
keyframe in one interval without measured headroom would leave at twice the old pace and a
low-buffer bottleneck (DSL, 4G, a Wi-Fi AP) would partly drop it. History: it used to be squeezed
into 4 ms (at 120 fps a keyframe of hundreds of KB left at several hundred Mbit/s, filled the path
queue and the receiver socket buffer — 64 KB on Windows — and was lost whole, triggering another
equally large keyframe); later it was spread over 0.8 intervals at target bitrate even if the link
gave ten times more (each frame arrived ~13 ms later than needed at 60 fps).

- `PacingConfig { gain, share, keyframe_intervals, keyframe_intervals_measured }`; `Default` uses
  the module constants (no env reading, so a stray variable cannot change tests).
- `PacingConfig::from_env()`: defaults overridden by `COROOM_PACING_SHARE` (0.05–1),
  `COROOM_KEYFRAME_PACING_INTERVALS` and `COROOM_KEYFRAME_PACING_INTERVALS_MEASURED`
  (0.25–`KEYFRAME_PACING_INTERVALS`) when present, finite and in range; otherwise ignored. For A/B
  comparison with `coroom host` without rebuilding; only the app uses it, never tests.
- `pacing_pace(target_kbps, probe_kbps, estimate_kbps, gain) -> (pace_kbps, headroom)`: pace is
  `max(gain × target, measured)` capped at `PROBE_MAX_PACE_KBPS` (min 1), where
  `measured = max(PROBE_START_SHARE × probe, estimate)`. The user max does not bound the pace (the
  rate controller already applies it to `target_kbps`). Without probe or estimate (`None`, 0) the
  pace is `gain × target`. `headroom` = `measured ≥ KEYFRAME_HEADROOM × gain × target`.
- `pacing_duration(bytes, pace_kbps, interval, keyframe, headroom, capped, pacing)`: time to send
  `bytes` at `pace_kbps` (≥ 1), at most: capped keyframe `CAPPED_KEYFRAME_INTERVALS`; capped frame
  `CAPPED_INTERVALS`; keyframe with headroom `keyframe_intervals_measured`; keyframe
  `keyframe_intervals`; otherwise `share` (all × interval). `capped` means the pace is the rate
  controller's burst ceiling (the link lost when exceeding it): squeezing into 30 % of the interval
  would send at ~3× the ceiling and the link limiter would drop it again.
