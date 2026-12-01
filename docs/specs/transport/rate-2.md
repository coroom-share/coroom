# coroom-transport: rate

## rate::probe

- `probe_due(now)`: whether a ceiling probe is due; returns the train pace (clamped to
  `1..=media::PROBE_MAX_PACE_KBPS`) and records it as pending. With a pending probe, never. Without a ceiling,
  delegates to `reprobe_due`. With a ceiling, every `probe_interval`, only when quiet (no cut under check, no
  unverified raise, loss ≤ inherent + `LOSS_GROW`/2, ≥ 2×`BURST_HOLD` since the last cut):
  - target limited by the ceiling (≥ 0.9 × cap × `BURST_TARGET_SHARE`): train at `PROBE_STEP` × cap (more is
    needed). After `TRAIN_FAILS` failed trains: if the last train room ≥ `RAISE_ROOM` × the half-step raise,
    raise the ceiling with the video itself (remembering the old one); otherwise the ceiling is the link's and
    the interval doubles. No train in either case.
  - target not limited but the ceiling throttles pacing (natural pace > cap; frames spread out, later): train
    at max(step, natural pace); if the link passes it, the ceiling is unnecessary.
  - otherwise none: a train above a policer would cost video datagrams for nothing.
- `reprobe_due(now)` (private): probe without a burst ceiling.
  - After congestion bounded the measurement (`distrust_probe`): if the path is quiet (hold over, queue below
    half the threshold, loss ≤ inherent + `LOSS_GROW`/2) and the bounded value limits the target, a train at
    the previously measured rate (≥ `PROBE_STEP` × current) every `probe_interval`: clean → the measurement
    returns there at once (stepping by `PROBE_STEP` every `PROBE_INTERVAL` took half a minute after a cut to the
    minimum); lossy → delivered is what passes now and the wait doubles. Without it the bounded value never rose:
    the target only grew to `DELIVERED_HEADROOM` × delivered and with an encoder spending what the image needs
    it stayed pinned low for minutes (seen through the relay: 8 Mbit/s target with a clean 40 Mbit/s probe).
  - At startup (no congestion yet) the staircase may under-measure (through the relay it measured 46 Mbit/s on a
    path passing > 60, and the target stayed at `PROBE_START_SHARE` of it). While the measurement limits the
    target, a train at `RAMP_STEP` × measured every `RAMP_INTERVAL` raises it; the ramp ends when a train no
    longer measures `RAMP_MIN_GAIN` more or loses datagrams. A train never exceeds `PROBE_MAX_PACE_KBPS`: if that
    cannot measure `RAMP_MIN_GAIN` more, there is nothing to ramp (on a LAN the staircase already measured it).
  - Also requires `probed × PROBE_START_SHARE < max_kbps`.
- `distrust_probe(at)` (crate-private to `rate`): congestion with the target at `at` kbit/s contradicts that the
  link passes more: the measurement is bounded to `at` and the previous (larger) value is kept as `distrusted`
  for re-probing; the target no longer grows from it until another clean probe.

## rate::probe_result

- `on_probe(now, pace, kbps, lost, sent)`: result of a probe train sent at `pace` kbit/s; `kbps` is what it
  delivered (from dispersion; `None` if unmeasurable), `lost` of `sent` datagrams were lost.
  - Clean = at most one datagram in fifty lost (that much is the link's, not the rate's) and delivered
    ≥ 0.9 × pace. Periodic = it matches the pending probe; non-periodic (startup staircase) trains count as the
    last probe.
  - The train rides on the video already being sent: clean → the link passes both (measurement = pace + sent
    video, never lowered). Lossy → the train filled the link and delivered is almost all that passes (video
    barely fits between its datagrams; adding it would count twice): measurement = min(delivered, pace).
    Train room = delivered + sent video.
  - Ceiling, clean, periodic: interval resets, train failures reset; if pace ≥ natural pacing the link handles
    pacing bursts and the ceiling (and its raise, snapshot and failures) is removed; otherwise the ceiling rises
    to pace, remembering the old one for `RAISE_VERIFY`.
  - Ceiling, lossy, periodic: the ceiling stays (it was the link's), interval doubles, train failures +1.
  - No ceiling, clean, periodic: interval resets; if the measurement reaches the pre-congestion value, stop
    re-probing; on the startup ramp, if it did not gain `RAMP_MIN_GAIN`, the train can give no more and the
    ramp ends.
  - No ceiling, lossy, periodic: interval doubles; on the ramp it ends (the train reached the link) and a short
    train does not lower the measurement (video congestion does that).
  - Non-periodic lossy (startup staircase vs a policer, > 1 datagram lost), when there is no ceiling or no
    ceiling cut yet: ceiling = max(0.95 × delivered, min/`BURST_TARGET_SHARE`, existing ceiling); both
    estimates bounded to ceiling × `BURST_TARGET_SHARE`; next probe waits 4 × `PROBE_INTERVAL` (the ceiling is
    a fresh measurement; probing again soon would only cost video datagrams).

## rate::burst

- `update_burst(now, utilized)` (crate-private to `rate`): burst ceiling maintenance; cuts while loss depends on
  rate and checks each cut against its prediction; without loss the ceiling stays (probes raise it).
  - Nothing within `BURST_HOLD` of the last cut. An unverified raise older than `RAISE_VERIFY` is accepted.
  - After a cut only post-cut loss counts (the window still carries pre-cut loss).
  - Noise = 2·sqrt(p(1−p)/objects) with p = max(measured, inherent) ≤ 0.5 (with inherent at 0 initially, noise
    was 0 and 0.8 % Wi-Fi loss cut continuously). Excess = loss − inherent − noise.
  - Pending cut check (needs `MIN_CHECK_OBJECTS`): predicted = max(0, 1 − (1 − p₀)/r); spread = 2σ of the pooled
    difference. Met (loss − inherent ≤ predicted + noise + `CHECK_MARGIN`) → success (−½ failure; at 0, forget
    the snapshot). Rose beyond spread (intras the loss itself requests, heavier content) or dropped beyond
    spread without meeting (cut not yet enough) → neither counts; may cut again. Otherwise failure +1: at
    `BURST_CHECKS`, inherent loss = max(inherent, min(max(series mean, loss), `LOSS_CUT`)), restore the snapshot
    (ceiling, and both estimates not below it), reset, mark cut time; below it, re-check the same cut without
    cutting further (if loss was random, the second failure undoes it without having sunk the target).
  - Loss during `PROBE_GUARD` after a ceiling train belongs to the probe.
  - Cut when excess > `LOSS_GROW`/2 (between 1 and 2 % GCC still grows, and a policer dropping 1–2 % of packets
    drops several frames per second), the target is in use and no probe guard:
    - if a raise is unverified, the raise overflowed: return to the remembered ceiling (which passed clean)
      without cutting further, bound both estimates, double the probe interval;
    - otherwise snapshot (first time), base = min(ceiling, natural pace) (natural pace defaults to
      estimate/`BURST_TARGET_SHARE`), ratio = min(`BURST_CUT`, 0.95 × (1 − loss)) (what passed of the old pace
      fits, with 5 % margin), ceiling = max(base × ratio, min/`BURST_TARGET_SHARE`), record the cut for checking,
      bound both estimates to ceiling × `BURST_TARGET_SHARE`.
  - Inherent loss decays slowly (`×0.998 + loss×0.002`, half-life ~17 s) when current loss is below half of it
    (Wi-Fi improving).

## rate::update

- `update(now, input) -> u32`: process one report and return the resulting target. Order: queue, loss and
  throughput windows; delay estimate (fast-path or windowed queue → cut every `ADJUST_PERIOD`; else ECN → −10 %;
  else queue < half threshold → +5 % capped, unless held); the growth cap is max(`DELIVERED_HEADROOM` ×
  delivered, `PROBE_START_SHARE` × probed, current) bounded by ceiling × `BURST_TARGET_SHARE` (never below
  current), unlimited without a rate window. Then the burst ceiling runs first (while it checks its own cut,
  pre-cut loss does not cut again). Then GCC: loss > `LOSS_CUT` and no burst cut pending within `BURST_HOLD` →
  every `LOSS_PERIOD` loss estimate = current × (1 − loss/2); loss < `LOSS_GROW` → +5 % capped every
  `ADJUST_PERIOD`; in between, hold (delay estimate rules). Both estimates clamped to `[min, max]`; output
  hysteresis applied. Any queue/ECN/loss cut calls `distrust_probe`.

## rate::measure

- `update_loss`: appends (lost, sent) objects; accumulates into the pending cut and the burst snapshot; trims to
  `MAX_LOSS_REPORTS` and `LOSS_WINDOW`; loss = Σlost/Σsent (unchanged when the window has no objects).
- `update_throughput`: appends (received, sent) bytes; trims to `MAX_LOSS_REPORTS`; keeps the first report
  outside `RATE_WINDOW` (it provides the start instant of the interval covered by the next).
- `update_queue`: per-report OWD minimum into the base (10 s) and recent (500 ms) windows; smoothed queue and
  instantaneous queue (report minimum − base). Reports without OWD samples are ignored.
- `update_output`: hysteresis — a change ≥ `OUTPUT_STEP` applies immediately, smaller ones at most once per
  `OUTPUT_PERIOD`.

## rate::window

- `MIN_WINDOW` = 64 KiB: minimum media congestion window.
- `WINDOW_RTT_FACTOR` = 1.5: window factor over bitrate × RTT. `quinn`'s pacer spreads the window over one RTT:
  with ×2, bursts went at 2.5× the target and filled the path queue.
- `ACK_DELAY_ALLOWANCE` = 25 ms: ACK delay added to the RTT; QUIC's default `max_ack_delay` (RFC 9000 §18.2).
  Bytes stay in flight until their ACK arrives and `quinn`'s RTT already discounts that delay: with a window of
  `target × RTT` on a LAN (1 ms) any delayed ACK (busy receiver, Windows timer) capped the connection to the
  minimum window per ACK wait (64 KB per 25 ms ≈ 20 Mbit/s).
- `OUTAGE_ALLOWANCE` = 2 s: network outage the window absorbs without filling. What is sent during an outage is
  lost, but `quinn` counts it in flight until a later ACK declares it lost. With only 1.5 × BDP, a 40 ms outage
  filled it, the connection stopped sending and came back on QUIC's PTO, which doubles per unanswered attempt:
  after a 600 ms outage, 600 ms more without video. Rate control and media pacing set the pace; this window was
  never meant to throttle them.
- `media_window(target_kbps, rtt)`: `target × (RTT + ACK_DELAY_ALLOWANCE) × WINDOW_RTT_FACTOR`, at least
  `MIN_WINDOW`.
- `controller_window(target_kbps, rtt)`: max of `media_window` and the bytes of `OUTAGE_ALLOWANCE` at the target.

## rate::congestion

- `CongestionShared`: state shared between a connection and its congestion controller (atomics, `Relaxed`).
  `new(target_kbps) -> Arc<Self>` (window starts at `MIN_WINDOW`); `set_target_kbps` / `target_kbps` (bitrate
  the window depends on); `ecn_events` / `loss_events` (cumulative congestion events reported by `quinn`);
  `window()` (last computed window, bytes).
- `MediaController`: `quinn` congestion controller that never throttles media below their target. Window =
  `controller_window(target, rtt)` (stored into the shared state on each query); RTT from `on_ack`;
  `on_congestion_event` counts ECN events (`quinn` reports ACK CE marks as congestion with `lost_bytes == 0`)
  separately from loss events; the window is not reduced by congestion. `shared()` returns the shared state.
  Compared with `quinn`'s BBR in the spike `tests/spike.rs`.
- `MediaControllerFactory::new(shared) -> Arc<Self>`: builds one `MediaController` per connection path, all
  with the same shared state (also after path migration); initial RTT 333 ms (RFC 9002) until the first ACK.
- `Congestion`: congestion controller choice for media connections — `Media` (default; `MediaController`),
  `Bbr` (`quinn` BBR, spike reference), `Standard` (`quinn` default CUBIC, for connections without media such as
  signaling, which must not depend on the video bitrate). `factory(&shared)` (crate-private) builds the `quinn`
  factory.

## rate::tests

Unit tests (22), split into `growth`, `limits`, `probe`, `burst`, `loss`, `congestion`, with shared helpers in
`rate/tests.rs`: 50 ms ticks; `run_with_usage` (sender sends `usage` × target, receiver gets it minus loss),
`run` (usage 1.0), `simulate` (a policed link tick by tick: frames leave in 30 % of the interval, ~3.3× average,
unless capped; probes leave and return in the same tick and a train above the link also takes 5 % of that
report's video), `startup_probes` (staircase 12.5/25/50/100 Mbit/s against a policer), `xorshift`
(deterministic generator). Notable scenarios: idle encoder does not grow the target; growth bounded by delivered
with loss between GCC thresholds; hold after a cut (fast path cuts on the second report); output hysteresis;
re-probe after congestion without a ceiling; an under-measured start (46 of 90 Mbit/s, encoder at 42 %) settles
within 5 s; a start measured at the train maximum is not probed again; a 10 Mbit/s policer settles within 5 s
without sawtooth; a lossy startup probe sets the ceiling before any video; probes raise/remove the ceiling and a
failed raise returns to it; 0.8 % random Wi-Fi loss with 2000 objects/s does not cut; rising loss after a cut is
not a success; network-matrix profiles `medium` (2 %, 30 ± 10 ms) and `bad` (5 %, 60 ± 20 ms) hold the bitrate
and recover from a transient 40 ms queue; window contract values (8 Mbit/s × 125 ms × 1.5 = 187.5 KB;
80 Mbit/s on a LAN = 390 KB; controller window covers 2 s outage = 20 MB).
