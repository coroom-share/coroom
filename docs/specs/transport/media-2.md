# coroom-transport: media

## media::timer

| Item | Value / rationale |
|---|---|
| `MIN_PACING_WAIT` (private) | 500 µs: a pacing wait may be skipped below this even if measured lag is lower; tokio timers tick in 1 ms, so a shorter wait wakes as late as not waiting |
| `MAX_TIMER_LAG` (private) | 50 ms cap on remembered lag: a half-second system pause must not disable pacing for the following frames |

- `TimerLag`: **measured** wake-up delay of pacing waits (actual wake − requested), moving average
  (1/4 weight per new sample), stored in µs in an `AtomicU32`. Unloaded it is timer rounding
  (0–1 ms); with saturated CPU (a game using all cores, a small runner) it rises to several ms, and
  sleeping to spread a frame's last packets only delays it: packets whose slot is closer than that
  lag go out without waiting. When a whole spread goes out without sleeping there is no new sample,
  so the remembered lag decays by 1/8 per spread and the next long wait re-measures it. Depends only
  on how long the last wait took, not on system or hardware.
  - `new()` (const, zero), `get()`, `observe(due, woke)` (late = `woke − due` saturating, capped at
    `MAX_TIMER_LAG`; `lag ← lag − lag/4 + late/4`), `decay()` (`lag ← lag − lag/8`),
    `worth_waiting(now, due)`: sleep only if `due − now > max(lag, MIN_PACING_WAIT)`.
- `send_paced(conn, packets, pacing, group, lag)` (private, async): sends packets spread evenly over
  `pacing` (packet i due at `start + pacing × i / n`), sleeping only when `worth_waiting`; bursts are
  thus at least `MIN_PACING_WAIT` (timer resolution) and, with saturated CPU, the measured lag.
  `SendDatagramError::TooLarge` drops that object and continues (path MTU dropped mid-frame by
  black-hole detection; later frames use the new size). Returns the number sent or the first other
  error. Calls `decay()` if nothing slept and n > 1.

## media::clock

| Item | Value |
|---|---|
| `CLOCK_SAMPLES` (private) | 8: samples for the RTT median; offset becomes stable after this many |
| `OFFSET_WINDOW` (private) | 32 `Pong` samples (one per `PING_INTERVAL`) among which the min-RTT one gives the offset |
| `MAX_OFFSET_SLEW_US_PER_S` (private) | 100 µs/s (100 ppm, more than any quartz oscillator drift) |

- `Clock`: local clock in µs since `origin` and estimate of the remote clock via `Ping`/`Pong`. The
  offset comes from the min-RTT sample of the last `OFFSET_WINDOW` (least queueing, least
  up/down asymmetry) and, once stable, does not jump: it slews toward that estimate at most
  `MAX_OFFSET_SLEW_US_PER_S`. Rationale: `Feedback` arrival stamps are in the remote clock with this
  offset and the sender's rate controller takes any rise of its one-way delay as queueing. With the
  median of the last eight samples, relay-path jitter (RTT 15–60 ms) moved it 3–5 ms every few
  seconds, and those jumps looked like 5–10 ms of queue that did not exist (right at the cut
  threshold): the target was cut with no real loss or queue and stayed low. On a direct connection
  (sub-ms RTT) the median barely moved.
  - `new()`, `with_origin(origin)` (several senders share one clock this way), `origin()`,
    `at_us(at)`, `now_us()`, `ping()` (`Ping { t: now }`), `pong(t)` (`Pong { t, t_recv: now }`).
  - `on_pong(now, t, t_recv)`: ignores `t` in the future; `rtt = now − t`,
    `offset = t_recv − (t + rtt/2)`; keeps the window; from `CLOCK_SAMPLES` samples sets/slews the
    stable offset.
  - `rtt()`: median of the last `CLOCK_SAMPLES` RTTs.
  - `offset_us()`: remote − local in µs: the stable one, or before `CLOCK_SAMPLES` samples the
    min-RTT sample's.
  - `remote_us_i32(at)`: `at` in the remote clock truncated to 32 bits, only once the offset is
    stable (`CLOCK_SAMPLES` pongs). These are `Feedback` arrival stamps from which the sender derives
    one-way delay and queueing: with an offset from one or two samples (± jitter) the median moved
    tens of ms as later ones arrived and the rate controller took the jump for queueing (at 120 ms
    RTT and 20 ms jitter the bitrate fell to the minimum and stayed). Until then `Feedback` carries no
    samples and the rate controller follows loss and throughput. Video starts without waiting.

## media::sender

`MediaSender`: media sender toward one connection (a peer or the relay). Methods take `&self`; it
can be shared with `Arc` between the frame-sending task and the control-reading task. Toward the
relay, one sender serves several guests: each reports its own `Feedback`
(`on_feedback_from` with one id per guest) and the sender keeps one rate controller per receiver;
`target_kbps` is the **minimum** of all (one stream for everyone) and FEC is sized for the receiver
with the most loss.

- `MediaSenderConfig { frame_interval, rate: RateConfig, pacing: PacingConfig }` (default 60 fps).
- `SendReport { sources, repairs, bytes }`: summary of one frame send (bytes include headers).
- `new(conn, config)`, `with_clock_origin(conn, config, origin)`: the host gives the same origin to
  all its senders so its clock stamps (audio's) are valid for any guest. Sets the connection's
  initial target from the rate config.
- `clock_us(at)`: `at` in the sender clock (the one answering receiver `Ping`s and used for OWD
  samples); lets the receiver place sender stamps in its own clock.
- `connection()`, `set_max_kbps(max)` (live, for all receivers, also those reporting later),
  `set_frame_interval(interval)` (live; pacing and FEC floor use it from the next frame),
  `frame_interval()`, `set_epoch_hint(u16)` (low 16 bits of the SFrame epoch in headers),
  `set_repair_ratio(r)` (clamped 0–1; normally computed from `Feedback`), `repair_ratio()`.
- `target_kbps()`: min of reporting receivers (initial while none reports).
- `rate()`: copy of the limiting receiver's rate controller (estimate, queue, loss).
- `queue_delay(now)`: the queue that receiver's controller measures (`RateController::queue_delay_at`,
  which fades with the age of the measure; zero while none reports). Chat pictures yield to it.
- `path_loss()`: highest loss (`RateController::loss`, 0..1) among the receivers that reported;
  `None` while none has (the host sizes game audio copies with it).
- `source_target_kbps(id)`: that receiver's target if it reported.
- private state (`sender::state`): `SentGroup` (track, group, source datagrams, send time µs,
  last served `Nack` and when — the same `Nack` arrives twice, by stream and control datagram, and
  the copy is not resent); `FeedbackSource` (per receiver: rate controller, repair ratio, last
  cumulative counters, best probe, last processed `Feedback` — the same one arrives twice and the
  copy is not reapplied); `SenderState` (history, repair ratio, sources, epoch hint, clock,
  cumulative sent objects/bytes per group (last 512), probe send paces, moving average of video
  objects per frame used to deduct the FEC-floor symbol from the encoder budget). The limiting
  receiver is the one with the lowest target.

### media::sender::plan

- `send_queue_delay()`: QUIC datagram queue expressed as time at the target bitrate.
- `stalled()`: queue delay > `STALE_QUEUE` (nothing leaves) or the limiting receiver's last
  measured path queue, less the time since that measurement, is > `STALE_QUEUE` (it leaves but
  accumulates ahead). The measurement comes from video groups only, and a stalled link gets no
  video: without the ageing the verdict never cleared and the link stayed without video while
  audio flowed (`rate::queue_delay_at`).
- `encoder_target_kbps()`: `target / (1 + ratio)` (≥ 1), so video + FEC add up to the target and do
  not exceed it (with 30 % FEC the path received 30 % more than the rate controller decided). With
  the FEC floor active, ratio ≥ 1 / average video objects per frame (when ≥ `FEC_FLOOR_MIN_OBJECTS`).
- `fec_floor()`: guest RTT > `FEC_FLOOR_RTT_INTERVALS` × frame interval (below that the `Nack`
  arrives in time and FEC would only spend bitrate). No measurement: false.
- `guest_rtt()`: QUIC RTT, end to end also via the relay (which only forwards the connection's
  packets).
- `pacing_plan() -> (pace, headroom)`: `pacing_pace` with the current target and the limiting
  receiver's probe or rate estimate (pacing at target when the link gives several times more only
  delays the frame). The target already includes `set_max_kbps`, so lowering it live lowers the min
  pacing pace at once. `pacing_kbps()` is its pace.
- `pacing_plan_capped()` (private): also whether the pace is a rate controller burst ceiling
  (`RateController::burst_cap_kbps`): then never exceeded and no keyframe headroom. Reports the
  natural pace to every receiver's controller (`note_pace`): without a ceiling an average frame
  leaves in `share` of the interval, i.e. at `max(target / share, pace)`; all receivers learn it (on
  the relay each has its own ceiling) and the lowest ceiling rules.

### media::sender::probe

- `probe_due()`: if any receiver wants a periodic ceiling probe (`RateController::probe_due`), the
  train pace (max over receivers).
- `send_probe(pace)`: `send_probe_train(pace, PROBE_PACKETS)`.
- `send_probe_train(pace, count)`: count ≥ 2 padding datagrams of `Track::Probe` (group = train id,
  max-size payload) at `pace` clamped to 1..=`PROBE_MAX_PACE_KBPS`; remembers the pace; returns the
  train id. The receiver answers with `ProbeResult`, handled by `handle_control`. Not media: neither
  in `Nack` history nor in sent counters for the rate controller. Error
  `TransportError::Protocol("the path only allows datagrams of N bytes")` if
  `max_packet < ObjectHeader::LEN + 64`.
- `on_probe_result(source, outcome)`: checks against the remembered send pace
  (`checked_kbps`); `None` (debug log "probe train discarded: it measured far above its send pace")
  if more than `PROBE_PACE_TOLERANCE` × pace (the receiver read the train in a burst, it did not
  measure the path). Stores the outcome with span adjusted to the accepted kbps (`span_for`) when it
  is the receiver's best and, while no `Feedback` has arrived, restarts its rate controller at
  `PROBE_START_SHARE` of it. Always feeds `RateController::on_probe` (startup ceiling if it lost,
  ceiling raise, or link measurement letting the target grow). Updates the connection target.
  Returns the accepted kbps.
- `probe(source)`: that receiver's best train.

### media::sender::frame

- `send_frame(track, group, keyframe, payload) -> SendReport`: splits `LENGTH_PREFIX + payload`
  into `symbol_size = max_packet − ObjectHeader::LEN` objects (last one flagged `LAST_OBJECT`,
  keyframes `KEYFRAME`), adds `ceil(count × ratio)` RaptorQ repair symbols (≤ count, ≤ u16::MAX;
  flag `REPAIR`, object = symbol index, padded block); video applies the FEC floor. Records
  cumulative counters, video objects average and history, then sends sources + repairs paced over
  `pacing_duration` of the current plan. Errors: path too small (as above);
  `TransportError::FrameTooLarge(len)` if object count exceeds u16 or length exceeds u32.

### media::sender::nack

- `on_nack(track, group, missing) -> usize`: resends the requested source objects (all if `missing`
  is empty) from history. The same `Nack` repeated within half an RTT is the stream/datagram copy and
  resends nothing (the receiver does not re-ask before 1.25 RTT). More than `NACK_BURST` objects (a
  whole keyframe) would be the same burst avoided when sending: they leave paced (as a keyframe) in a
  spawned task if a tokio runtime is present, and the count is returned; otherwise sent at once,
  returning how many succeeded. Debug log on paced resend failure: "could not resend what a Nack
  asked for".

### media::sender::feedback

- `on_feedback(fb)`: `on_feedback_from(DEFAULT_SOURCE, fb)`.
- `on_feedback_from(source, fb) -> target`: OWD samples = arrival (remote clock, 32-bit) − send
  time of the matching history group (wrapping i32). Only reports that advance are applied (counters
  are cumulative): an identical one, or one with lower `received_bytes` or `highest_group` is
  ignored — the same report arrives twice (datagram and stream) and, if one datagram was lost, its
  stream copy arrives after newer reports; applying an old one moved `last_received` back and the
  next report looked like double delivery. Computes deltas of lost objects, sent objects/bytes (from
  the cumulative entry covering `highest_group`), received bytes and ECN-CE (local QUIC events +
  reported), updates the receiver's rate controller, sets its repair ratio to
  `repair_ratio_for_loss(max(rate.loss, loss_fraction / 2))`, the sender ratio to the max over
  receivers, and the connection target to the min target. Returns it.
- `forget_source(source)`: drops that receiver's controller (guest left); ratio becomes the max of
  the rest (or `INITIAL_REPAIR_RATIO` if none) and the connection target is updated.

### media::sender::control

- `handle_control(msg, reply)` / `handle_control_from(source, msg, reply)`: handles the sender's
  messages (`Feedback`, `Nack`, `Ping` → `Pong` on `reply`, `Pong` ignored) and returns the others
  (`KeyframeRequest`, `Bye`, …). `ProbeResult` is processed and also returned so the session can
  log it (diagnostics). Debug log "could not answer the Ping".
