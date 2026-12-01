# coroom-transport: rate

## rate

Media rate control and the `quinn` congestion controller for media connections.

Layout: `rate.rs` (module root: `RateController` struct and private `BurstCut`/`BurstSnapshot`, re-exports),
`rate/{config, consts, controller, probe, probe_result, burst, update, measure, window, congestion}.rs`,
unit tests in `rate/tests.rs` + `rate/tests/*.rs` (they need private state: `probe_pending`, `last_cut`,
`burst_failures`, `burst_cut_at`, `OUTPUT_STEP`, `OUTPUT_PERIOD`). Public paths unchanged:
`coroom_transport::rate::*`; the crate root re-exports `Congestion`, `RateConfig`, `RateController`.

### Algorithm overview (RateController)

Inspired by **SCReAM** (RFC 8298). The receiver sends a `Feedback` every 50 ms with arrival timestamps, bytes
received, lost objects and ECN-CE marks. The sender estimates the path queue as the one-way delay (OWD) above
its 10 s minimum and adjusts the target bitrate. The target is the **minimum** of two estimates:

- **Delay estimate** (SCReAM):
  - No queue: gentle multiplicative growth, +5 % every 100 ms, up to `max_kbps`, but never above
    `DELIVERED_HEADROOM` × what the receiver says it **received** in the last `RATE_WINDOW`. Delivered bytes
    are the only measurement of the link and also tell whether the sender uses the target (with a still
    screen the encoder sends little and the target stays put; formerly it grew unbounded and the first intra
    after a scene change went out at a bitrate the path could not carry).
  - Queue above `QUEUE_THRESHOLD` and growing (or above twice the threshold): cut proportional to the excess,
    `cut = clamp(0.05 + 0.10 × (queue − threshold)/threshold, 0.05, 0.40)`; if the sender was using the target
    (`UTILIZATION`), also down to `DELIVERED_CUT` × delivered. After a cut no growth until the queue drops
    below half the threshold and `HOLD_AFTER_CUT` passes (formerly growth resumed 100 ms after a cut with the
    queue still full and cuts chained).
  - ECN-CE marks without a queue: −10 % (L4S-like reaction), with the same hold.
- **Loss estimate** (GCC, `draft-ietf-rmcat-gcc` §6): loss over the reports of the last `LOSS_WINDOW` below
  `LOSS_GROW` (2 %) grows (same delivered cap); 2–10 % holds; above `LOSS_CUT` (10 %) cuts by `loss / 2`
  every 300 ms (`LOSS_PERIOD`). Two estimates are needed because random loss on a bad link (no queue) is
  covered by FEC and `Nack`: with a single estimate, cutting on every 2 % sank it to the minimum, and at the
  5 % loss of the `bad` network profile it never recovered from a queue cut (found by the network matrix).

**Queue measurement**: the minimum OWD of the reports in the last `QUEUE_WINDOW` (500 ms) above the 10 s
minimum (`BASE_WINDOW`), smoothed `0.7·old + 0.3·new`. A real queue raises the minimum, jitter does not (with
60 ± 20 ms and ~15 samples in the window the minimum exceeds the 10 ms threshold with ~1 % probability; a
growing queue is detected within 500 ms). Formerly the per-report median was used, and with 30 ± 10 ms jitter
the "queue" hovered around 10 ms with no queue at all, sinking the bitrate. Fast path: two consecutive reports
whose minimum exceeds the base delay by `FAST_QUEUE` are a certain queue (with ±30 ms jitter and three samples
per report one report does this by chance every ~10 s, two in a row every ~40 min) and cut without waiting
for the window: a large queue (an intra that does not fit) is detected in 100 ms instead of 500.

**Burst ceiling** (`burst_cap_kbps`): a link with a policer (many ISP uplinks, some routers) drops what exceeds
its capacity without queueing, so delay gives no warning and the resulting loss (2–10 %) fell in the band
treated as random: the target did not drop and frames were lost continuously (intras were requested, which
overflowed again). What overflows is not the average but the rate at which each frame leaves (pacing squeezes
it into as little as 30 % of the interval: ~3× the average). The ceiling is what the link passes without loss;
the target is bounded to `BURST_TARGET_SHARE` of it and pacing never exceeds it.

- **At startup** the link probe goes out as a staircase of rates; a train that loses datagrams says how much
  passes and the ceiling starts there (`on_probe`).
- **With loss** above its noise (two standard deviations of a binomial using the larger of the measured loss
  and the link's inherent loss) and the target in use, the ceiling drops to what passed of the pace frames
  were leaving at (`note_pace`), with 5 % margin and at least to `BURST_CUT`, every `BURST_HOLD` while it
  persists (GCC loss cutting waits for that check). Every cut is verified: if loss comes from overflow,
  lowering the rate to a ratio `r` leaves it at `1 − (1 − p)/r` (almost always ~0). The check passes if the
  loss afterwards is within the prediction plus its noise and `CHECK_MARGIN`; if it rises (intras requested
  because of the loss) or drops a lot without reaching it (cut not yet enough) it does not count; if it stays
  the same, it fails. With `BURST_CHECKS` failure score the loss does not depend on rate (bad Wi-Fi, covered by
  FEC and `Nack`): the cut is undone and that loss is recorded as inherent to the link, slowly forgotten if
  the link improves.
- **Without loss the ceiling does not move** (no sawtooth): **periodic probes** (`probe_due`) raise it when the
  target reaches it, with a train at `PROBE_STEP` × ceiling every `PROBE_INTERVAL`. If it passes clean the
  ceiling rises there and the previous one is remembered: if loss appears within `RAISE_VERIFY`, it returns to
  it without cutting further and probes are spaced out (doubled up to `PROBE_MAX_INTERVAL`); if the train
  already exceeds the natural pacing rate, the link tolerates the bursts and the ceiling is removed.

**What the probe measured** (startup and ceiling probes) also lets the target grow up to `PROBE_START_SHARE` of
it even when the encoder is not using it: if it only spends what the image needs, the target (its cap) must
already be high for peaks. A queue, ECN or a loss cut bounds it to the target at that moment; without a burst
ceiling, once the path is calm, a train at the previously measured rate re-checks it (`probe_due`).

**Output hysteresis** (`target_kbps`): a change < `OUTPUT_STEP` (10 %) is applied at most once per
`OUTPUT_PERIOD` (1 s), so the encoder is not reconfigured on every report.

**ECN**: `quinn` 0.11 marks ECT(0) and processes ACK ECN counters but does not expose to the receiver how many
packets arrived with CE. So `Feedback::ecn_ce` is 0 from the receiver and the sender uses the ECN events its
congestion controller sees (`CongestionShared::ecn_events`) instead.

## rate::consts

| Constant | Value | Meaning |
|---|---|---|
| `QUEUE_THRESHOLD` | 10 ms | queue above which the sender reduces bitrate |
| `FAST_QUEUE` | 50 ms | queue that two consecutive reports suffice to treat as certain (`queue_delay_now`); cuts without waiting for `QUEUE_WINDOW`. 5× the threshold: the network-matrix jitter (up to ±20 ms) never reaches it in one report |
| `BASE_WINDOW` (private) | 10 s | window of the OWD minimum (path base delay) |
| `QUEUE_WINDOW` | 500 ms | short OWD-minimum window used to estimate the queue (filters jitter) |
| `RATE_WINDOW` | 500 ms | window over which sent and delivered rates are measured (`delivered_kbps`) |
| `MIN_RATE_SPAN` (private) | 200 ms | minimum span the rate window must cover to be valid (with less, one early/late report skews rates by ½ or 2×) |
| `DELIVERED_HEADROOM` | 1.25 | delay-based growth cap over delivered in `RATE_WINDOW`. With the target in use and no loss, delivered sits a bit below the target (which already rose) and the cap allows +5 %; with the encoder sending < ~80 % of target it brakes growth |
| `UTILIZATION` | 0.75 | share of the target the sender must be sending for a queue cut to go below delivered too; with much less (still screen) delivered says nothing about the link and only the proportional cut applies |
| `DELIVERED_CUT` | 0.90 | on a queue cut with the target in use, the estimate drops at least to this share of delivered (what arrived was already more than the path passed without queueing) |
| `HOLD_AFTER_CUT` | 1 s | no growth after a queue/ECN cut for this long (and until the measured queue is below half the threshold): the cut must drain the queue before probing again |
| `PROBE_START_SHARE` | 0.7 | share of the link probe measurement the target starts at (`restart`) and may grow to: the probe measures the bottleneck with a short burst; rate control does the rest (+5 % per 100 ms without queue) |
| `LOSS_GROW` | 0.02 | loss below which growth is allowed (GCC) |
| `LOSS_CUT` | 0.10 | loss above which the loss estimate is cut (GCC) |
| `ADJUST_PERIOD` (private) | 100 ms | period of increases and of queue/ECN cuts |
| `LOSS_PERIOD` (private) | 300 ms | minimum period between loss cuts |
| `LOSS_WINDOW` | 1 s | loss is the fraction over the objects of the reports in the last second (like GCC's RTCP interval). A 50 ms report carries ~10 objects at 30 fps: at 5 % loss one lost object is already 10 %, and deciding on that cut randomly |
| `MAX_LOSS_REPORTS` (private) | 256 | cap on reports kept in `LOSS_WINDOW` and `RATE_WINDOW` (20 expected; guards against a flooding peer) |
| `OUTPUT_PERIOD` / `OUTPUT_STEP` (private) | 1 s / 0.10 | output hysteresis |
| `BURST_CUT` | 0.85 | maximum ratio a burst-ceiling cut leaves (of the pace frames were leaving at) |
| `BURST_HOLD` | 1 s | minimum time between burst-ceiling cuts (time for the effect to show in the loss window) |
| `PROBE_STEP` | 1.25 | how far above the ceiling a periodic probe train goes; if clean, the ceiling rises there |
| `PROBE_INTERVAL` | 4 s | wait between periodic ceiling probes; doubles with each failed probe (ceiling was the link's) up to `PROBE_MAX_INTERVAL`, resets on each success |
| `PROBE_MAX_INTERVAL` | 64 s | maximum wait between ceiling probes |
| `RAMP_INTERVAL` | 500 ms | wait between ramp probes without a ceiling while the measured value limits the target and the path is clean. Streaming must settle within 5 s; at `PROBE_INTERVAL` it took 30–40 s |
| `RAMP_STEP` | 2.0 | how far above the measured value each ramp train goes |
| `RAMP_MIN_GAIN` | 1.1 | gain a clean ramp train must add to the measured value to keep ramping; less means the train measured no more than before (the link, or the train's maximum pace) and the ramp ends |
| `TRAIN_FAILS` | 2 | consecutive failed ceiling trains before trying the raise with the video itself: a train rides on top of the video and against a small-bucket policer the sum does not pass although the video alone at the new rate would. The video raise is undone like a train's (`RAISE_VERIFY`) and spaces out later ones |
| `RAISE_VERIFY` | 5 s | after a probe raises the ceiling, window in which overflow loss returns the ceiling to the remembered one without cutting further (the raise is what failed) |
| `RAISE_ROOM` | 1.2 | margin over the new ceiling that the last train plus video must have passed to try a raise with the video (pacing spreads only the video; FEC repair and audio also cross the link) |
| `MIN_CHECK_OBJECTS` | 600 | objects a cut check must cover; with fewer, 2–4 % random loss measures almost nothing for a second (~150 objects/s at 1.5 Mbit/s) and the cut looked right |
| `PROBE_GUARD` | 1.3 s | after a ceiling probe, loss does not cut: a train above the policer also takes some video packets (drains its bucket) and that says nothing new. Loss window is `LOSS_WINDOW` |
| `CHECK_MARGIN` | 0.0025 | minimum margin, besides measurement noise, for post-cut loss to count as predicted |
| `BURST_TARGET_SHARE` | 0.7 | share of the burst ceiling the target is bounded to: an average frame leaves at the ceiling in 70 % of the interval, leaving room for repair, audio and timer lateness (without it each frame would start a bit later than the previous) |
| `BURST_CHECKS` | 2.0 | failure score (+1 per failed check, −½ per success) at which loss is deemed inherent to the link: one failure may be an intra or a draining queue, and small random loss sometimes measures under a point over one second |

## rate::config

- `RateConfig { min_kbps, max_kbps, start_kbps }`: target bitrate limits in kbit/s (`max_kbps` is the user's).
  `Default`: 1080p60 AV1/HEVC "good" of `docs/development/architecture.md` §2.1 — starts at 8 Mbit/s, range 1–50 Mbit/s.
- `RateInput<'a>`: a `Feedback` translated by the sender.
  - `owd_us`: one-way delays in µs (unknown constant offset; only variation matters).
  - `loss_fraction`: fraction (0..1) of source objects lost in the network since the previous report.
  - `sent_objects`: source objects covered by `loss_fraction` (its weight in `LOSS_WINDOW`); 0 means the report
    says nothing about loss.
  - `ecn_ce`: new ECN-CE marks since the previous report.
  - `received_bytes`: media bytes the receiver got since the previous report (headers and repair included).
  - `sent_bytes`: media bytes the sender sent between what the previous report covered and this one.

## rate (root types)

- `RateController`: SCReAM-like sender rate control (see overview). Private state includes the delay and loss
  estimates, loss/throughput/OWD windows, output with hysteresis, hold deadline, burst ceiling and natural
  pace, probe scheduling (interval, last probe, pending train pace, unverified raise with previous ceiling,
  last clean probe measurement, distrusted pre-congestion measurement, ramp flag, consecutive train failures,
  last train time and train room), last burst cut under check, failure score and snapshot, loss object count
  and inherent loss.
- `BurstCut` (private): a burst-ceiling cut pending verification — loss before the cut and the objects it was
  measured with, the ratio the cut leaves (new ceiling / previous pace), lost and sent objects since the cut.
- `BurstSnapshot` (private): state before burst cuts started failing, restored if loss turns out inherent —
  lost/sent objects since it started (mean loss of the series), ceiling, both estimates.

## rate::controller

- `new(config)`: starts at `start_kbps` clamped to `[min, max]` (`max` raised to at least `min`).
- `note_pace(kbps)`: sender reports its natural pacing rate (without the ceiling); reference for the first
  ceiling cut.
- `burst_cap_kbps()`: burst ceiling (rounded, ≥ 1) if the link has shown overflow loss.
- `inherent_loss()`: link loss deemed random (0..1).
- `probed_kbps()`: what the link probe measured (clean pace, or delivered if lossy, plus concurrent video), as
  long as no congestion signal contradicts it (queue, ECN or a loss cut bound it).
- `probe_interval()`: current wait between ceiling probes.
- `config()`: limits in use.
- `set_max_kbps(max)`: change the maximum live (host changes quality with the room open); lowering lowers the
  target at once, raising lets it grow from where it is; `min` and `start` are clamped to the new max.
- `restart(kbps)`: restart at `kbps` clamped to `[min, max]`, no hysteresis (used with the link probe result
  before the first frame instead of `start_kbps`).
- `target_kbps()`: encoder target bitrate, with hysteresis.
- `estimate_kbps()`: internal estimate without hysteresis (min of both estimates).
- `base_owd_us()`: base one-way delay (minimum of the long OWD window, in µs of the sender clock as estimated
  by the receiver; ~RTT/2 without a queue). `None` without samples.
- `queue_delay()`: smoothed queue estimate.
- `queue_delay_now()`: unfiltered queue of the last report (its OWD minimum over the base delay); rises as soon
  as the path queues, may show a few ms of jitter that is not queue.
- `queue_delay_at(now)`: `queue_delay_now()` less the time since the report that measured it (a queue drains in
  real time once nothing feeds it); zero without a measurement. Reports without delay samples do not refresh it.
- `loss()`: loss over `LOSS_WINDOW` (0..1).
- `delivered_kbps()` / `sent_kbps()`: what the receiver got / the sender sent over `RATE_WINDOW`; `None` until
  the window spans `MIN_RATE_SPAN`.
- `window_rates()` (private): `(sent, delivered)` kbit/s over `RATE_WINDOW`. Each report carries what happened
  since the previous one, so the first in the window only provides the start instant.
