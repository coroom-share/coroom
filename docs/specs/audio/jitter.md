# coroom-audio: jitter

## jitter

Adaptive per-sender jitter buffer.

It stores a sender's Opus packets by sequence number (`seq` of the audio header, which counts the
packets **sent**, without gaps even while the sender is silent) in `SLOTS` slots reserved at
creation: nothing is allocated afterwards. Each packet carries one or two 10 ms **frames**
(`frames` of the header, `JitterBuffer::push_frames`); everything is measured and sized in frames,
not packets: the queue, the jitter (one sample per frame: the window is `JITTER_WINDOW` frames,
2 s, whether packets are 10 or 20 ms) and the adjustment periods. Playback asks for the next thing
with `JitterBuffer::pop` when the previous one has just finished playing (one frame, or the two of
a 20 ms packet).

**Adaptive target, measured in time, not frames.** The relative transit delay of each packet is
`arrival − capture` (in different clocks: only their differences matter), and its jitter is how
much it exceeds the minimum of the last `JITTER_WINDOW` frames; packets that arrive after their
turn count too, since they are exactly the ones the buffer must learn to wait for. The **margin**
is the **p99 of the jitter**, plus whatever A/V sync asks for. The **lead** of a frame is how long
before playback asks for it it arrived, and its **nominal lead** is that lead plus its own jitter:
the lead it would have had arriving with the best transit of the window. The nominal lead is the
same for every frame of a steady sender (each one adds what its arrival took away), so its minimum
over the last second (`TRIM_WINDOW_FRAMES`) minus the margin measures the surplus without counting
the jitter twice (comparing with the smallest lead, which already has the worst jitter subtracted,
needed twice the margin and left one frame too many queued when the phase against the device fell
short).

The buffer keeps that **slack** (nominal lead minus margin) between zero and one packet:

- it **trims** one frame when a whole packet is surplus (at most once per `ADJUST_PERIOD_FRAMES`,
  with a little hysteresis so it does not trim what it would have to stretch again); the queue
  left by a stall is trimmed at once as soon as ten consecutive frames confirm it, without waiting
  for the second;
- it **stretches** with one PLC frame when the typical (smoothed) slack drops below zero, or
  immediately if a recent frame fell a whole frame below.

Since the slack is computed with the current margin, a margin that rises with a burst of late
packets stretches at once, and one that falls trims when the window passes. The published target
(`JitterBuffer::target`) is the margin plus the frames of one packet: from `MIN_TARGET` (one 10 ms
packet without jitter) to `MAX_TARGET`, plus the A/V sync adjustment
(`JitterBuffer::set_extra_delay`), which never takes it below the measured jitter.

Measuring the lead in time, rather than counting queued frames, is what allows a one-frame target:
with the queue counted in whole frames, the phase between arrival and the device request (0 to
10 ms, drifting with the clocks) forced one extra frame always (10 to 20 ms of waiting with 1 ms of
jitter); now the wait is the jitter plus that phase. The margin is the p99 and not the maximum
because every change of target costs artefacts (stretching when it rises, trimming when it falls):
a single late packet is concealed once and does not move the target for two seconds; from three
in the window, it does.

## Constants

| Item | Value / behaviour |
|---|---|
| `SLOTS` | 64: buffer slots (640 ms of 10 ms frames) |
| `MAX_PACKET` | 1500: max bytes per packet (a 10 ms Opus packet fits easily) |
| `MIN_TARGET` | 10 ms: one frame (the packet playing) without margin, on a link without jitter |
| `MAX_TARGET` | 60 ms: maximum target, not counting the A/V sync adjustment |
| `JITTER_WINDOW` | 200: 10 ms frames used to estimate jitter (2 s), one transit sample per frame |
| `MAX_PACKET_FRAMES` | 2: 10 ms frames per packet at most (20 ms, as the audio header) |
| `ADJUST_PERIOD_FRAMES` | 10: frames between two trims or stretches |
| `TRIM_WINDOW_FRAMES` | 100 (1 s): frames in which the slack must not drop below one packet to trim. A change in arrivals or device pace has to show in the window (otherwise it trims, misses the next one and fills again), and an empty spell from longer ago does not hold the trim back |
| `DTX` | `0b001`: audio header flag: the sender stops after this frame (silence or DTX); the queue emptying then is not a loss. Same values as `coroom_proto::audio::AudioHeader` |
| `FEC` | `0b010`: the packet carries in-band FEC of the previous frame |
| `DRED` | `0b100`: the packet carries DRED |
| `MAX_REDUNDANT_LEAD` | 2: packets of extra margin at most while copies arrive |
| `REDUNDANCY_HOLD` (private) | 500 packets (5 s of 10 ms packets) without a copy before the extra margin is dropped |

Private tuning:

- `LOSS_ADVANCE_FRAMES` (2): consecutive frames without a packet taken as **lost** (concealed and
  skipped) when the queue is empty, before treating it as a stall. With one packet queued, the
  frame due missing with nothing behind is the normal case of a lost packet: waiting would play
  two PLC frames per loss and grow the queue by one. If the packet arrives later it is counted as
  late (and two late ones in the window do not move the p99).
- `UNDERRUN_CONCEAL` (20, 200 ms): frames concealed in a row after the queue empties (without DTX)
  before priming again: past `LOSS_ADVANCE_FRAMES` it is a network stall, filled with PLC without
  advancing, and audio continues as soon as the next packet arrives (with more delay, trimmed
  later).
- `MAX_EXTRA_FRAMES` (20): largest A/V sync adjustment, in frames.
- `MIN_SAMPLES` (10): transit samples needed to trust the jitter percentile; before, the margin
  is one frame or the largest jitter seen, whichever is more.
- `JITTER_PERCENTILE` (0.99): the jitter percentile used as margin.
- `TRIM_HYSTERESIS_US` (a fifth of a frame, 2 ms): the slack must exceed one packet by this to
  trim, so a trim leaves it above zero with some air. Without it, the noise of the device pace
  (PipeWire requests with a quantum of 128 fall up to 2 ms off the 10 ms grid) or the slow drift
  between clocks caused trim/stretch pairs (two artefacts) with nothing changed. A little is
  enough, because the jitter of each arrival no longer enters the slack (the nominal lead removes
  it). Stretching does not wait: below the margin more than 1 % arrive late and each late one is a
  concealed frame.
- `PRIME_GUARD_US` (= `TRIM_HYSTERESIS_US`): air added when priming: playback starts when the frame
  due has waited the margin plus this. The starting slack depends on the phase between arrival
  and device request (0 to one frame); without the air, a start with under 2 ms of slack arrived
  late in its first second with requests off the grid. Equal to the trim hysteresis so the start
  never lands in the band trimmed a second later.
- `seq_after(a, b)`: `a` comes after `b` in 32-bit circular arithmetic.
