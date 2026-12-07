# coroom-session: remote::audio::sealer, remote::audio::capture, remote::audio::redundancy, remote::audio::voice, remote::audio::stream, remote::audio::links, remote::audio::playout, remote::audio::marks, remote::audio::housekeeper, remote::audio::play, remote::audio::output, remote::audio::reader, remote::audio tests

## remote::audio::sealer

- `Sealer`: encodes, prefixes the header and encrypts the packets of one track. Reserved buffers
  (`opus`, `plain`, `sealed` with +64 bytes for SFrame overhead). Encryptor only when the session
  uses SFrame (`core.sframe`); it sends as the ring's own leaf and follows it (made before the
  guest joins the group, it seals nothing until the leaf is known, never as the host). `copies`: how many earlier packets each
  packet carries (`redundancy::History`), set by the game capture loop.
  - `new(core, profile, track, bitrate) -> Result<Self, String>`.
  - `seal(pcm, frames, capture_us, extra_flags, timeline) -> Result<&[u8], String>`: encodes
    `pcm` (10 or 20 ms), sets `FEC` when the encoder uses FEC and the packet is SILK/hybrid, `DRED`
    when the encoder uses DRED, puts the copies of the last `copies` packets that fit before the
    frames (`REDUNDANT`; with `copies` 0 the history is dropped), increments `seq` (wrapping), encrypts with the track as metadata;
    marks `Encoded` and `Encrypted`.
- `frames_of(frame_ms)`: 2 ten-ms frames for ≥20 ms, else 1.
- `read_packet(source, frames, frame, pcm)`: reads `frames` consecutive 10 ms frames into `pcm`;
  returns the capture instant of the first.

## remote::audio::capture

- `game_capture_loop(core, source, bitrate, frame_ms, out)` (crate): thread `audio-cap` (host):
  game audio → Opus → SFrame → all guests. Real time; applies a pending app filter
  (`core.game_filter`) each iteration (warns "this audio source cannot split by application:
  sending everything" if unsupported); skips encoding without targets; `capture_us` from
  `out.host_us` (0 if unknown); records `Sender` timeline and sent count. Every `LOSS_REFRESH`
  (50) packets sets the sealer's copies from `out.loss()` (`copies_for_loss`) and logs
  `game audio redundancy` (info, copies and loss) when it changes.

## remote::audio::redundancy

Game audio is CELT: Opus in-band FEC is SILK only and DRED is a speech vocoder, so before this the
game track had no protection at all (field report: 1.2 % of frames concealed, FEC 0 and DRED 0).
Each packet now carries whole copies of the previous ones, sized to the loss the host measures
on the video of the same paths:

- `copies_for_loss(loss)`: `UNMEASURED_COPIES` (1) without a measurement; 0 below `ONE_COPY_FROM`
  (0.5 %); 1 below `TWO_COPIES_FROM` (10 %); `MAX_REDUNDANT` (2) from there. One copy costs one
  more packet of jitter margin on the receiver and doubles the game audio bitrate (~128 kbit/s);
  at 5 % random loss it already recovers every loss (test below), and the second copy only pays
  off when two packets in a row are lost, at another 10 ms.
- `MAX_REDUNDANT_BYTES` (900): copies plus frames per packet, within one datagram with the SFrame
  and media headers; copies that do not fit are left out, the newest first kept.
- `History`: the last `MAX_REDUNDANT` packets sent; `blocks(copies, primary_len)` the newest
  `copies` within the budget, `push(packet)`, `clear()`. Warnings: "no game
  audio: {err}" (start or encoder failure), "the game audio stopped: {err}" (read failure, ends).

## remote::audio::voice

- `sends_voice(control, vad)`: whether a voice frame is sent (and counts as "talking"): push-to-talk
  key state or VAD, and not muted, allowed, and `mic_gain > 0` (zero own volume would be inaudible,
  so it counts as muted: not sent and not announced as talking).
- `voice_capture_loop(core, input, processor, frame_ms, control, out)` (crate): thread
  `voice-cap`: mic → processing → VAD or PTT → Opus → SFrame → targets. Encoder failure: warns
  "no voice: {err}", disables voice, returns. From then on it accepts new mics (`RunningFlag` on
  `mic_running`) even if the first fails or stops. The mic is opened **before** going real time
  (opening can take seconds when it fails). If the mic does not open or stops, it reports once
  (`MicUnavailable`/`MicLost`), disables voice, stops "talking", and waits (`DEAD_DEVICE_POLL`)
  for `replace_mic`; only ends with the session. A new mic arrives already open; the old one is
  sent back to be released by the requester. Mic gain applied after processing, clamped to i16.
  On going quiet one last frame is sent with `DTX` so the receiver knows it is not a loss. Frames
  are skipped until the guest knows the host clock (first `Pong`) and, with SFrame, until the
  guest knows its own leaf (the sealer refuses before; the test
  `a_voice_sealer_made_before_joining_sends_from_the_leaf_learned_later`).

## remote::audio::stream

- `Stream`: what one sender plays on one track: jitter buffer, decoder, PCM (20 ms stereo max),
  `pending` samples of a second already-decoded 10 ms frame (20 ms packets) and its capture,
  `last_packet`.
  - `new(track, source)`, `frame_len()` (10 ms × channels).
  - `push(packet)`: a copy (`redundant`) goes to `push_redundant`, a packet to `push_frames` and
    sets `last_packet`; playout and the tests use this one path.
  - `tick(now) -> Option<(offset, Heard)>`: one 10 ms frame for now (samples at `pcm[offset..]`);
    `None` if nothing to play. Second half of a 20 ms packet: offset = frame length, capture
    +10 000 µs, no arrival. Decode error: PLC frame without marks. Loss: recovers with FEC/DRED
    from the next packet or PLC (notes recovery unless the loss is a stretch); a lost 20 ms packet
    is two frames, the second also concealed.
- `Heard`: what a sender gave this frame (track, capture µs, arrival), marked after writing it;
  concealed frames have no capture.
- `profile_of(track)`: `Game` → `Profile::Game`, `Voice` → `Profile::Voice`.

## remote::audio::links

Channels between playback (possibly on the device's real-time thread) and the housekeeping
thread: bounded and reserved at creation; playback only uses `try_send`/`try_recv`, so it never
allocates, waits or takes ledger locks. Everything crossing them is by value and fixed size.
- `Links` (playback side): `heard` (marks of each played frame, to the ledger), `snapshots`
  (counters and sync every `PUBLISH_TICKS`), `video` (capture/presentation pairs of video frames
  from the ledger, for A/V sync), `spare_game`/`spare_voices` (senders prepared with buffer and
  decoder reserved, for the first packet of a new sender), `retired` (forgotten senders, released
  outside real time). `HousekeeperLinks`: the other ends.
- `HEARD_QUEUE` 512 (17 senders × 2 frames of slack, plenty for a housekeeping stall),
  `SPARE_VOICES` 2 (voices that can start talking between two housekeeping passes). Snapshots
  queue 2, video `VIDEO_WINDOW`, spare game 1, retired `MAX_VOICES + 1`.
- `DeviceStats`: output underruns/overruns (`AudioSink::device_counters`), stored by the thread
  that owns the sink and published by playback.
- `Snapshot`: per-buffer counters and, on the guest, a copy of the sync state (for percentiles).
- `publish(ledger, streams, device)`: sums buffer counters per track (max for gap, target and
  p95) and stores them in the ledger with the output counters (common to both tracks: same value
  in each); only tracks that had streams.

## remote::audio::playout

- `Playout`: frame-by-frame playback: buffers, decoding, mixing, marks and sync. Driven by
  `audio-play` with the sink queue or, in pull mode, by the device from its real-time thread:
  nothing here allocates, sorts or takes ledger locks (all that goes through `Links` to the
  `Housekeeper`). Fields include `anchor` (capture mark, local instant, tick when renewed) and
  `closed` (packet channel closed: session ending).
- `ToLocal`: converts a frame's 32-bit host-clock `capture_us` to a local instant.
- `Playout::new(control, render, packets, to_local, channels, links)`.
- `accept`: stores a packet in its sender's buffer; a new sender takes a prepared one (if none is
  left the packet is dropped until the next pass); at most `MAX_VOICES` voices.
- `fill(out, now) -> bool`: drains arrived packets, mixes game (unless muted, with its gain) and
  voices (skipping locally muted ones, which still keep their pace so they come back instantly;
  per-voice gain set on the mixer only when it changes, so normal-volume voices do not use mixer
  entries). `false` if the packet channel closed.
- `discard() -> bool`: with no working output, drops what arrived (undecoded) so no stale queue
  remains when sound resumes. `false` if the channel closed.

## remote::audio::marks

`Playout` timing, marks and publication.
- `local_capture(capture_us)`: local instant of a host-clock capture mark. The session conversion
  (`to_local`) takes the link clock lock: called once every `SYNC_TICKS` frames to renew the
  anchor; other marks are placed relative to it (same clock; the estimated offset changes slowly).
- `played(out, decided, played_at)`: feeds AEC render, records marks of what played (real frames
  only; concealed ones have no capture; a full `heard` channel drops the mark), feeds game frames
  to `AvSync`; every `SYNC_TICKS` frames reads video pairs and sets the game buffer's extra delay
  from `AvSync::recommend` within the buffer's range; every `PUBLISH_TICKS` sends a snapshot (lost
  if the previous one was not collected) and retires idle voices.
- `snapshot()`: buffer counters and sync copy without allocating.
- `retire_idle(now)`: forgets voices silent for `IDLE_SOURCE`, released on the housekeeping
  thread; if the channel is full the voice stays until next time (mix order does not matter).

## remote::audio::housekeeper

- `Housekeeper`: what cannot run in real time: forwards marks and counters to the ledger,
  computes sync percentiles, brings the video frames sync needs to the player, prepares new
  senders and releases retired ones.
  - `tick()`: non-blocking: refill spares, drop retired, forward video pairs (full channel: the
    player is not playing game audio, frames not needed), record heard marks, publish snapshots,
    and every `STATUS_PERIOD` (500 ms) publish who talks (`talker_label`) and `status_label`.
  - `refill()`: keeps one game sender and `SPARE_VOICES` voice senders prepared; warns
    "audio: {err}" if a decoder cannot be created.
  - `finish(playout)`: last tick and final snapshot.

## remote::audio::play

- `Player` (crate): `sink`, `control`, `render` (AEC: what plays goes to own-voice processing),
  `av_sync` (guest: sync with video).
- `play_loop(core, player, packets, to_local)` (crate): thread `audio-play`. With a pull sink
  (`AudioSink::start_pull`) the device asks for each frame exactly when needed and this thread only
  watches and does housekeeping; otherwise this thread decides each frame as soon as the sink has
  room, one frame before it plays, and housekeeping runs on `audio-stats`. If the output does not
  open or stops, reports once (`AudioIssue`), drops incoming audio and waits for
  `replace_speaker`; only ends with the session. Publishes `speaker_format` while running.
  Spare senders are prepared before anything plays.
- `swap_speaker(core, control, sink, live, restart)`: adopts an output requested while running and
  answers whether it opened: `Incompatible` if pull support differs; stops the current one (if
  live) and `restart` opens the new one; on failure reopens the old one (if it was live; if that
  fails too, reports `SpeakerLost`).
- `lose_speaker(core, control, …)`: output stopped: report once, stop it, fall back (audio-fallback.md).

## remote::audio::output

- `play_pull`: pull mode: the device calls playback from its thread; this thread does
  housekeeping every `PULL_WATCH`. The playout mutex is only taken by the device while playing
  (and by this thread at the end), so it is uncontended (except an instant when switching outputs,
  with the old one already stopped). Without a working output, arriving audio is discarded so that
  on return what plays is current. Warns via `SpeakerUnavailable` if the first start fails.
- `play_push`: queue mode: waits for sink room, then decides what plays; this thread sets the
  sink pace (real time `audio-play`); housekeeping in a scoped `audio-stats` thread (warns "no
  audio counters: {err}" if it cannot be spawned). Without a working output, drops arriving audio
  every `DEAD_DEVICE_POLL` until another is chosen.

## remote::audio::reader

- `AudioReader` (crate): thread `audio-net`: reads the audio datagrams of a connection and hands
  them to `handle` (SFrame, header and channel to `audio-play`) on its own real-time thread,
  outside the network runtime that shares its threads with video, QUIC and control, so a large
  keyframe does not delay audio. Ends when the connection or session closes, or on `stop`.
  - `spawn(core, connection, handle) -> Result<Self, String>`; error "could not create
    `audio-net`: {err}".
  - `stop()`: stops it without waiting (exits within `READER_POLL`, 100 ms).

## remote::audio tests (`audio/tests/*.rs`)

control (extend_us, status texts, muted slots, mic gain and switch without thread, zero volume
counts as muted), gains (voice and game gain slots), mix (gain scales mix with limiter, game gain
leaves voices alone, mute wins), speaker (lost/never-opened output replaced in pull and queue
modes), voice (lost and never-opened mic replaced), stream (flag constants agree with the jitter
buffer, packet parsing, output underruns published, 20 ms packets play in two ticks), redundancy
(real game Opus packets at 5 % loss: without copies every loss is concealed, with the copies
`copies_for_loss` picks every one plays from a copy at one packet more of margin, 2 copies cost
another packet; the loss thresholds; the datagram budget), support
(flaky mic, counting output, test core, helpers).
