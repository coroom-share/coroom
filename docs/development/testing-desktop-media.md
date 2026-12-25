# Desktop media tests: matrix, pacing, soak, QA stream

End-to-end media tests of the `coroom` desktop crate (`apps/desktop/tests/`). Each one runs a real
`coroom-server` in process (see `tests/common`), a host and one or more in-process guests, all
encrypted. Test binary names (`coroom::matrix`, `coroom::pacing`, `coroom::soak`,
`coroom::qa_stream`) are used by the nextest groups in `.config/nextest.toml`.

## `matrix`: network matrix

One full session per network profile: host with synthetic 640×360 video at 30 fps (OpenH264) and
synthetic game audio, guest with a synthetic 60 Hz display and an audio output that records. The
guest measures:

- **fps** presented (presented frames over the time between the first and last presentation);
- **loss**: on the link (proxy or netem) and as seen by the receiver (`loss_percent`);
- **bitrate** reached (`target_kbps` of the rate control at the end);
- largest **gap** between two presentations, and **|A−V|** p95 of game audio against video.

Tests:

- `lossy_matrix` (always): the in-process `UdpLossy` proxy between guest and host, profiles
  `good`, `medium` and `bad`, 5 s each. The host advertises only the proxy, the guest nothing.
- `netem_matrix` (`#[ignore]`): real `tc netem` on `lo` (`sudo -n tools/netem.sh profile …`), all
  five profiles (`lan`, `good`, `medium`, `bad`, `bottleneck`), 30 s each. Skipped without `tc`,
  passwordless `sudo` or `sch_netem` (the Linux CI runs it apart). A guard always clears netem.
- `the_load_factor_is_measured`: the calibration factor from `common::load_factor` lies in 1–3.
- `pictures_do_not_disturb_a_tight_link`: the same 20 s session twice on a 1,200 kbit/s link, alone
  (`tight`) and with 256×256 noise pictures going both ways (`tight-pictures`). Functional: one
  exchange ends while video plays. Timing: at most 1 fps and 10 ms of median latency worse, video
  target at 70 % or more. Own bounds, 27 fps, 1.2 s (an intra frame takes that there) and 100 ms.

Profile names are shared data with `tools/netem.sh` and `LossyConfig::profile`: they stay as is.

### Bounds per profile, derived from the design

- **fps**: the source gives 30. With per-datagram loss `p`, a frame of ~5 objects with 30 %
  RaptorQ repair (the share the measured loss asks for, `media.rs`) is lost only if more than 2 of
  7 datagrams drop: 0.4 % at `p` = 5 %; `Nack` recovers the rest. A frame waiting for its resend
  holds back the ones behind it (in-order delivery); they arrive together and only the last one is
  presented (newest first, for latency), so each wait costs about RTT / frame interval frames.
  Required: 95 % (28.5 fps) in `good` (RTT 30 ms, ~1 frame per wait), 90 % (27 fps) in `medium`
  (60 ms, ~2) and 85 % (25.5 fps) in `bad` (120 ms, ~4, plus some intra frames). `lan` uses the
  `good` bounds, `bottleneck` the `medium` ones.
- **gap**: a frame with a lost object waits for the resend up to the video deadline,
  `max(4 intervals, 3 RTT + 1 interval)`, capped at 400 ms (`coroom_transport::media`). If it still
  does not arrive it is dropped and the decoder has no reference until the intra frame requested
  then: one RTT plus two intervals (request, encode, send). Bound = deadline + RTT + 67 ms +
  2 × jitter, rounded: 250 ms in `good` (133 + 30 + 67 + 6), 400 ms in `medium` (213 + 60 + 67 +
  20) and 650 ms in `bad` (400 + 120 + 67 + 40). That is the worst case (two consecutive lost
  resends); normally gaps stay at 2–3 intervals. The 100 ms gate (2 %, 10 ± 5 ms) is still checked
  by `tests/remote`.
- **|A−V|** p95: the bound in `architecture.md` §2.2 is 40 ms without loss or jitter. With jitter
  the audio buffer raises its target by the jitter p95 plus one frame (`audio::jitter`), so twice
  the one-way jitter is added: 50 ms in `good` (± 3 ms), 60 ms in `medium` (± 10 ms) and 100 ms in
  `bad` (± 20 ms, with margin for losses hidden by PLC).
- **link loss**: the profile's loss within ±50 % or ±0.5 points: the test is the one it claims.

Presenting every frame and the link loss are functional: a failed session is repeated once (a
short one can fall outside the loss margin) and two in a row fail the test. fps, gap and |A−V|
depend on machine load: `timing_assert!`, with gap and |A−V| scaled by `common::load_factor`.

## `pacing`: pacing with measured headroom

Local loop: host with a 1080p synthetic source with noise (`NoisyCapturer`: the plain pattern
compresses too well; noise in the low bits makes the encoder spend several Mbit/s on P frames
without OpenH264's scene-change detector turning them into intra frames, as pure noise does) and
a windowless guest through a real server on `127.0.0.1`, with a 10 Mbit/s maximum bitrate
(`MAX_KBPS`). The link probe runs at `probe_pace_kbps` (100 Mbit/s for that maximum) and measures
the local loop, so pacing spreads each frame at 70 % of the measured rate (70 Mbit/s) instead of
the user maximum. Measured in the host ledger: the `encrypted → sent` span (frame FEC and pacing;
see `send_loop` in `coroom_session::remote::host`).

Pacing only sees bytes and cadence, not resolution, so the two profiles reproduce what the
reference PC measured at 10 Mbit/s through the frame sizes they produce:

- 60 fps (1080p60): frames of ≥ 7.8 KB, which the previous rule spread at 1.25 × the maximum and
  always clipped to 30 % of the interval, 5 ms (measured: 4.3–5.2 ms p50, two thirds of the ~7 ms
  from capture to presentation); at the measured rate, ~21 KB take 2.4 ms.
- 30 fps (720p30): frames of ≥ 15.6 KB, clipped to 10 ms (measured with package 1.6.15: 10.4 of
  11.7 ms); at the measured rate, ~42 KB take 4.8 ms.

Bounds are computed from what the session itself measured (bytes per frame and the probe result),
not fixed figures, so they hold with any encoder and runner:

1. the previous rule would have clipped the mean frame to 30 % of the interval (frames are large
   enough for the test to be the one it claims to be);
2. p50 stays below the time the mean frame's bytes take at 70 % of the probe result plus
   `TIMER_SLACK`: spreading follows the measured rate;
3. p50 stays below what the previous rule would have taken with the same bytes (without granting
   it the same timer slack, which it also had).

It also checks that the probe measured real headroom (≥ 50 Mbit/s towards the guest). The bound
is on the median: the first frames may leave before the probe result arrives (still at the
maximum's rate), intra frames are spread over one interval and the runner adds noise to a few.

Bounds 2 and 3 depend on the spreading thread waking up on time: with a saturated CPU (a 2-core
runner encoding and decoding 1080p in debug) each pacing wait wakes 2–3 ms late and the median
rises to 8 ms with no change in rate. So they live in the `#[ignore]` tests (`-- --ignored`, on
the reference PC next to `qa_stream`); CI keeps the load-independent checks: the probe measures
and all frames arrive. The probe measuring more than twice the maximum (it never exceeded it
before) also depends on load (the probe is a timed burst) and uses `timing_assert!`, like bounds 2
and 3. Frame size is only required to come near the previous rule's clip (half of it): an encoder
that cannot keep up on the runner produces fewer bit/s, which says nothing about spreading; on the
reference machine there is a ~3× margin over the clip.

Constants: `CAPTURE` 1920×1080 (with low-bit noise the encoder reaches the sizes the previous
rule clipped); `SECONDS` 2 for CI sessions (enough for the probe, sent on connect, and for frames
to arrive); `LATENCY_SECONDS` 5 for the timing sessions (p50 over all their frames);
`SESSION_LIMIT` 90 s. `TIMER_SLACK` 2 ms: `tokio` timers tick at 1 ms and round each wait up (up
to 1 ms extra per frame); with the runner's four cores busy encoding and decoding, the waking
thread also waits for its scheduler turn (another millisecond); FEC, datagrams and the hop from
the `send` thread to the runtime add a few hundred µs in debug. Measured on the runner: 0.9 ms
over nominal at 30 fps and 1.3 ms at 60 fps. Test names start with `a_`…`d_` to fix their order.

## `soak`: long-running leak check

Real server, a host with synthetic video (640×360 at 30 fps, OpenH264) and synthetic game audio,
and **two guests** in process presenting and playing continuously (their audio output plays in
real time but discards what it plays, unlike the recording test sink). Every interval it records,
for the whole process:

- resident memory (`/proc/self/statm`, resident pages × page size; page size is `KernelPageSize`
  of the first region in `/proc/self/smaps`: 4 KiB on x86-64, 4, 16 or 64 KiB on aarch64);
- open descriptors (`/proc/self/fd`);
- threads (`Threads:` in `/proc/self/status`);

and that both guests keep presenting. It fails if:

- the linear regression of memory over the last 2/3 of the run (the first third is warm-up:
  buffers, allocator caches, jitter buffer) has a **significant** positive slope: t statistic > 3
  and, at the same time, a projected growth above 64 MiB in 8 hours (more than ~136 KiB per
  minute); both conditions keep allocator noise or a tiny but "significant" slope from failing it;
- descriptors or threads grow in that window (last − first > 2 descriptors or > 1 thread);
- a guest stops presenting.

Linux only (`/proc`). It is `#[ignore]`: 8 hours by default. The always-run
`the_regression_finds_a_leak_and_ignores_noise` checks the regression on synthetic data
(100 KiB/min leak with ±2 MiB noise; noise only).

With glibc, run it with fixed allocator thresholds (`GLIBC_TUNABLES`). With the defaults the
`mmap` threshold is dynamic (it rises after freeing a large block, up to 32 MiB) and each
per-thread arena grows to its historical maximum, so resident memory climbs in 3–9 MB steps at
random moments (an intra frame larger than the previous ones, a burst after a resend) and then
stays flat: not a leak, but over 15 minutes the regression mistakes it for one. With fixed
thresholds it measures what the program retains (15 minutes: −10 KiB/min with them, +1 206 KiB/min
in steps without them).

```text
export GLIBC_TUNABLES=glibc.malloc.mmap_threshold=131072:glibc.malloc.trim_threshold=131072:glibc.malloc.arena_max=2
COROOM_SOAK_MINUTES=15 cargo test --release -p coroom --test soak -- --ignored --nocapture
cargo test --release -p coroom --test soak -- --ignored --nocapture     # 480 minutes
```

`COROOM_SOAK_INTERVAL_SECS` changes the sampling period (60 by default; for trying the test out).

## `qa_stream`: QA with the machine's real codecs

Uses the real codecs found by probing (NVENC, Vulkan Video, VA-API…), a real in-process server
and a synthetic source, looking for failures. All tests need a GPU, take minutes and are
`#[ignore]`:

```text
cargo test --release -p coroom --test qa_stream -- --ignored --nocapture --test-threads=1
```

- `qa_matrix`: resolutions and fps from 64×64 to 8K and from 10 to 240 fps, odd sizes; one room
  per case, 5 s of video (at most 300 frames). Fails at the end if a case presented less than
  90 % of the expected frames or ended with an error. `QA_ONLY=1920×1080@240` repeats one case.
- `qa_live_changes`: with a guest watching, live changes of source (resolution and fps), codec
  and bitrate, then a burst of 20 changes every 150 ms alternating source and codec without
  waiting for them to settle. After each step the guest must keep presenting at the new size
  without anyone leaving. The room opened with a 1920×1080 cap: larger sources are reduced keeping
  their aspect ratio (`proto::video::fit`) and everything comes out with even sides (a 1199×808
  window arrives as 1198×808).
- `qa_odd_cases`: join and leave five times in the same room; two guests at once (probed decoder
  and software decoder); kicking the newest guest (the other keeps watching, the kicked one ends
  with a reason); two reconnections in a row; the host closing the room with the guest inside
  (the guest ends without hanging); 10 % loss with 20 ± 10 ms between host and guest at 1080p60.
- `qa_more`: odd size when opening (1001×701 with a 1000×700 cap gives 998×700, keeping its
  aspect ratio); a guest that only decodes H.264 (OpenH264) next to one with everything (the host
  must drop to a common codec for both, using the calibrated encoder, and go back up when the
  limited one leaves); 4:4:4 when encoder and guest support it (otherwise 4:2:0, without failing).
- `qa_server_dies`: the server goes down mid-session; prints guest states and events.
- `qa_freezes`: 3 minutes at 1080p60 on a clean network and 3 more with 1 % loss and ±5 ms
  jitter (an ordinary wifi). Measures every gap between presented frames and the per-second
  latency: a freeze shows as a long gap, accumulating latency as seconds whose maximum shoots up
  (counted above 50 ms and 100 ms). The ledger keeps the last 4096 frames (~68 s at 60 fps), so it
  is read every 20 s and accumulated per frame. `QA_MINUTES` changes the duration.
- `qa_live_resolution_fps`: maximum resolution and fps changed live (`VideoChange::max_size` and
  `fps`) from a 2560×1440 60 fps source: lower and raise the cap (also above the source, odd and
  with another aspect ratio), fps from 15 to 240, a burst of 30 changes every 100 ms alternating
  both, and invalid values (0×0, 1×1, 0 fps) that must return an error without bringing anything
  down. Prints the size and fps the guest sees after each step (measured over 2 s). `QA_ENCODER`
  (`nvenc`, `software`) and `QA_DECODER` (`vulkan`, `nvdec`, `software`) pin the host encoder and
  guest decoder (probed ones by default).
- `qa_policed_link`: a link with a policer (like many ISPs' uplink): `QA_RATE_MBPS` (28 by default)
  dropping the excess without queueing, and a noisy source asking for more than fits, at `QA_FPS`
  (60), for `QA_SECONDS` (40). No bitrate cap, as in the application. Prints every second the fps
  the guest presents, the frames it loses and the host target, and at the end how long it took to
  settle (last second with losses) and the losses since second 5.
