# coroom-audio: jitter items, push, pop, conceal

## jitter items

- `FrameRef<'a> { seq, capture_us, flags, frames, arrived, data }`: the packet due: sequence,
  sender capture stamp (µs, host clock, 32 bits), audio header flags, 10 ms frames it carries (1
  or 2), arrival instant and the Opus packet.
- `Lost<'a> { seq, capture_us, next, stretch, frames }`: a frame to conceal: the missing sequence,
  the estimated capture (the previous one + one packet), if known; the following packet
  (`seq + 1`) with its flags if it arrived (for FEC or DRED); `stretch` when it is a frame inserted
  to lengthen the buffer, not a loss; the 10 ms frames to conceal (those of the lost packet; one
  when stretching).
- `Pop<'a>`: what `pop` returns: `Frame(FrameRef)` (the packet due), `Plc(Lost)` (a frame to
  conceal: PLC, or FEC/DRED with the next packet), `Wait` (nothing to play yet: initial priming,
  or the sender went silent after a frame flagged `DTX`).
- `JitterStats`: `received` (packets accepted), `played` (frames played from their packet),
  `concealed` (lost frames concealed with PLC, FEC or DRED), `recovered_fec`, `recovered_dred`,
  `recovered_redundant` (frames played from a copy carried by a later packet, `push_redundant`),
  `late` (packets after their turn), `duplicates`, `underruns` (times the queue emptied in the
  middle of a phrase), `trimmed`, `stretched`, `max_gap_frames` (longest run of frames without a
  packet, concealed or waiting, once started), `target_ms` (margin plus one packet, with the sync
  adjustment), `jitter_p95_ms` (informative), `jitter_p99_ms` (the margin kept), `level_frames`
  (smoothed queue), `lead_ms` (typical lead of the frame due).

## JitterBuffer

`JitterBuffer`: the buffer of one sender (`Default` = `new()`; `Debug` shows next, primed and
stats). Its state lives in `jitter/mod.rs`; `push`, `pop` and `conceal` add `impl` blocks.

- `new()`: empty buffer; margin one frame until there are measurements.
- `stats()`: counters.
- `target()`: the margin (p99 of jitter plus the sync adjustment) plus the frames of one packet,
  plus one packet per copy distance while copies arrive (see `push_redundant`).
- Margin details: the measured jitter is capped so that margin plus one packet stays within
  `MAX_TARGET`; the sync adjustment can delay audio but never bring the margin below the measured
  jitter: with less margin any slightly late arrival is concealed with PLC, and a run of them
  sounds robotic.
- `set_extra_delay(extra_ms)`: extra delay (or less, if negative) asked by A/V sync, in ms; floor
  division into frames clamped to ±`MAX_EXTRA_FRAMES`.
- `extra_delay_ms()`: current extra delay in ms.
- `extra_delay_range_ms()`: `(0, MAX_EXTRA_FRAMES × 10)`: nothing below (the target already is the
  measured jitter) and up to 20 frames above.
- `note_recovery(recovery)`: records how the last lost frame was recovered (statistics).

## jitter::push

- `push(seq, capture_us, flags, packet, arrived) -> bool`: stores packet `seq` of one 10 ms frame;
  whether it was accepted.
- `push_frames(seq, capture_us, flags, frames, packet, arrived) -> bool`: the same with the frames
  of the packet (1 to `MAX_PACKET_FRAMES`). Empty packets or packets over `MAX_PACKET` are
  refused. A packet after its turn does not play, but its transit is exactly what the margin must
  cover, and nothing is trimmed until the window passes (`late`, the trim windows marked with
  `i64::MIN`). A packet `SLOTS` or more ahead resets the buffer (the sender restarted or there
  was a long cut). A repeated packet counts as `duplicates`.
- `push_redundant(seq, capture_us, flags, frames, packet, arrived) -> bool`: stores a copy of
  packet `seq` carried by a later packet, only where the packet itself is missing: never before
  the first packet, after its turn, beyond the highest packet received, over a present packet or
  more than `SLOTS` ahead. A copy is not an arrival: no transit sample, no `received`, no
  `duplicates`; the frame it plays counts as `recovered_redundant`. `arrived` is that of the
  carrier moved back by the copy distance, so its lead is that of the missing packet. Each copy
  also keeps the extra lead: the distance between the copy and the highest packet (at most
  `MAX_REDUNDANT_LEAD`) in packets is added to the margin until `REDUNDANCY_HOLD` packets pass
  without a copy. Without it a copy that is one packet behind arrives after its turn whenever the
  margin is under one packet (measured: 21 of 51 losses concealed at a 14 ms target).
- Transit: `arrival (local clock) − capture (sender clock)` in 32 bits, one sample per frame, so
  the window covers the same audio time with 10 or 20 ms packets.
- `update_target`: recomputes the margin from the window percentiles (sorting a copy inside the
  struct: a few microseconds, no allocation). Up to `MIN_SAMPLES` samples the margin is one frame
  or the largest jitter seen, whichever is more; afterwards the p99, never above the third largest
  sample: with a full window they are the same sample, and while it fills two isolated late
  packets do not move the margin (the p99 of under 100 samples would be the maximum).
- `queued`: 10 ms frames queued from the one due up to the highest received packet: the frames of
  each present packet and, for each gap, those of one sender packet.

## jitter::pop

`pop(now) -> Pop`: what to play now; called when what the previous call returned has just played.

1. What played since the previous call, in frames, drives every period. The margin follows every
   arrival: a burst of late frames raises it as soon as they are three, not on the next pass.
2. Priming: playback starts when the frame due has waited the margin plus `PRIME_GUARD_US` (or the
   first arrival has, if the frame due is missing), or when more than one target is queued.
3. Device stall: a request that comes one whole frame or more after its pace (only the pace of
   requests counts, never a late arrival; the first request after priming has nothing to compare
   with). Everything queued meanwhile is surplus for certain.
4. Windows: those of the last frames; an empty spell from seconds ago does not hold back trimming.
5. Trim: with surplus slack the packet due is trimmed if present (and more are behind). Two
   packets or more are surplus if over the last `ADJUST_PERIOD_FRAMES` the slack did not drop below
   the packet plus one frame (a burst after a device or network stall): all surplus but one are
   trimmed at once (leaving at least one frame of slack), because each extra frame is latency for
   as long as it takes to leave and a 50 ms jump sounds like a 10 ms one; the rest is trimmed one
   period later. One packet is surplus if over a whole `TRIM_WINDOW_FRAMES` the slack never fell
   below the packet plus the hysteresis. After a device stall the surplus by the slack of the
   frame due is trimmed in the same request, leaving the slack right at the margin (whole
   packets): our own clock measured the delay. Only present packets are trimmed (a gap is a loss,
   not surplus), always leaving one behind.
6. Stretch: missing slack inserts one PLC frame without advancing. At once if one of the last
   frames fell a whole frame or more below the margin (the margin just rose with a burst of late
   packets, or arrivals were suddenly delayed: the next one may be late); otherwise, once per
   period, when the typical nominal lead has fallen below the margin. A late packet in the window
   holds back trimming but is no reason to stretch, or each would cost three artefacts.

## jitter::conceal

`pop_inner`: delivers the packet due, or what replaces it.

- Present: `Pop::Frame`, advancing one sequence; the next call counts its frames as elapsed.
- A gap with something behind: a loss (the frames of one sender packet), `Pop::Plc` with the next
  packet if it arrived.
- Empty queue after speech: the first `LOSS_ADVANCE_FRAMES` frames are losses (concealed and
  skipped); then up to `UNDERRUN_CONCEAL` frames are a stall, concealed as stretch frames without
  advancing (the first counts one underrun).
- Otherwise (the sender went silent with DTX, or the queue has been empty too long): primes again
  with whatever arrives first, whatever its sequence (if the pause was the sender's, what it sends
  when it returns is not late), and returns `Pop::Wait`.
