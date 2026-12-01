# coroom-session: latency, lobby

## latency

Per-stage timestamps and their percentile summary. Split into `latency/stage.rs`, `audio.rs`,
`summary.rs` (types, `InputLatency`/`LinkSummary` Display), `display.rs` (`AudioSummary`,
`LatencySummary` Display), `ledger.rs` (+ `ledger/audio.rs`, `ledger/summary.rs`); all re-exported
from `coroom_session::latency`.

Model:
- Each video frame carries one `Instant` per `Stage`. `LatencyLedger` keeps the marks of the last
  `LatencyLedger::WINDOW` frames and `LatencyLedger::summary` computes, for each span between
  consecutive stages and for the total `Captured → Presented`, the 50/95/99 percentiles and the max
  (nearest-rank percentile), plus drops, fps and actual bitrate. Used by `coroom probe`,
  `coroom join`, the overlay and the latency gates of the tests.
- Eight stages: SFrame encryption (`Encrypted`) and decryption (`Decrypted`) have their own. In the
  local loop nothing is encrypted and those two marks equal the previous one (0 span). In the remote
  session the guest receives the host's marks (`Captured`, `Encoded`, `Encrypted`, `Sent`) over
  control and places them on its own clock with the `Ping`/`Pong` offset; the `Sent → Received` span
  therefore includes that estimate's error (half the path asymmetry). The remote session adds the
  link summary (`LinkSummary`).
- The ledger also counts **image copies in CPU memory** per stage (`record_cpu_copies`): capture
  (shared memory or staging), encode (color conversion and GPU upload), decode (GPU download and
  copy to the output buffer) and present (plane upload). On the hardware zero-copy path they must be
  0; `LatencySummary::cpu_copies` gives the per-frame mean of each stage. In the remote session each
  end counts its own (host: capture and encode; guest: decode and present).
- It also records **audio** (`AudioStage`, `record_audio`): per track (game or voice) the marks of
  each frame at each end. The sender marks capture, processing (voice), encode, encrypt and send; the
  receiver marks the sender's capture (its `capture_us` converted with the session clock), received,
  decoded (on leaving the jitter buffer) and the estimated time it plays. The receiver's total
  `capture → played` is **mouth-to-ear**; `AudioSummary` gives it with the per-span breakdown,
  |A−V| (game audio/video sync), losses, PLC, FEC and DRED, jitter level and who is speaking.

### Constants
- `STAGES = 8`, `AUDIO_STAGES = 8`.
- `LatencyLedger::WINDOW = 4096` frames (also the cap for encoded-bytes and input-latency rings).
- `LatencyLedger::RECENT = 1 s`: span of the live measures (`fps_recent`, `bitrate_recent_kbps`),
  "per second" literally.
- Audio window (private): 2048 frames per track and side (20 s of 10 ms frames).

### Video types
| Item | Description |
|---|---|
| `Stage` | `Captured` (backend delivered the frame, capture event instant), `Encoded` (encoder returned it), `Encrypted` (SFrame encrypted it), `Sent` (last datagram left), `Received` (reassembler completed it), `Decrypted` (SFrame decrypted and authenticated it), `Decoded` (decoder returned the image), `Presented` (presenter finished `present`). `ALL` in order, `index()`, `label()` (English name for tables and overlay: capture, encoded, encrypted, sent, received, decrypted, decoded, presented). Serializes as the variant name. |
| `FrameTimeline { frame_id, marks }` | Marks of one frame indexed by `Stage::index`. `at(stage)`, `is_complete()` (all marks present), `span(from, to)` (time between two marked stages; 0 if the second was marked earlier). |
| `SpanStats { from, to, samples, p50_us, p95_us, p99_us, max_us }` | Percentiles of a span in µs; `samples` = frames with both marks. |
| `StageDrops { stage, count }` | Frames that never reached `stage`. |
| `StageCopies { stage, frames, total, per_frame }` | CPU copies of a stage: frames counted, total copies, mean per frame. |

### `LatencySummary`
Fields: `frames_in_window` (≤ `WINDOW`); `frames_captured`, `frames_presented` (since start);
`spans` (consecutive stages, in order); `total` (`Captured → Presented`); `drops` (per stage since
start, order of `Stage::ALL`); `drops_total`; `decode_errors` (frames the decoder rejected: corrupt
or missing references); `fps` (presented per second in the window); `bitrate_kbps` (actual encoded
bitrate in the window); `fps_recent` (presented in the last `RECENT`: what is shown live; the window
holds up to 4096 frames, 34 s at 120 fps, more than 2 min at 30, and took that long to reflect a fps
change); `bitrate_recent_kbps`; `video` (codec and backends in use, e.g. `AV1 · SVT-AV1 → dav1d`,
skipped if `None`); `cpu_copies` (stages that copy and counted some frame, `Stage::ALL` order);
`cpu_copies_per_frame` (sum; 0 on the zero-copy path); `link` (guest remote session only); `input`
(input latency: `received − sent` on the host with the synced clock; on the guest, the one the host
reports); `audio`. Optional fields are skipped when `None` in JSON.

- `drop_ratio()`: dropped / captured (0 to 1; 0 with nothing captured).
- `span_from(stage)`: the span starting at `stage`.
- `Display`: a table `Span | samples | p50 (ms) | p95 (ms) | p99 (ms) | max (ms)`, one row per span
  (`capture → encoded`…) and `Total (capture → presented)`; then
  `Drops: <stage n, ...> (<total> of <captured> captured in total, <x.x> %)` (capture stage omitted),
  `Presented: N · x.x fps · N kbit/s encoded`, optional `Video: …`,
  `CPU copies per frame: x.x (<stage x.x, ...>)`, then the link, input and audio blocks.

### `InputLatency`
Guest→host input latency and events applied/dropped: `samples` (packets with send time),
`p50_us`/`p95_us`/`p99_us`/`max_us`, `applied`, `dropped` (permissions, pause, age or the system
refused them), `queue_p50_us` (capture → send on the guest), `network_p50_us` (send → received on
the host, synced clock), `inject_p50_us` (received → injected on the host), `repaired` (sequence
gaps, lost datagrams, reconciled with the packet's state).
- `from_samples(samples, applied, dropped)`: stats of capture → injected samples in µs (sorted here).
- `with_stages(queue, network, inject, repaired)`: adds the per-stage medians and repaired gaps.
- `Display`: `Input (capture → injected): p50 … · p95 … · p99 … · max … ms (N samples) · stage p50:
  queue …, network …, injection … · N events applied, N dropped, N gaps repaired`.

### `LinkSummary`
Remote link state that accompanies the guest's summary: `path` (`"direct"` or `"relay"`), `remote`
(address of the other end: host or relay), `rtt_ms` (QUIC smoothed RTT), `target_kbps` (target
bitrate the host applies: the minimum across guests), `loss_percent` (objects lost on the network
before FEC and NACK), `groups_dropped` (missed their deadline), `groups_recovered` (by FEC and
NACK), `epoch` (current MLS epoch), `safety_number` (with the host, 60 digits in 12 groups),
`peer_fingerprint` (host identity fingerprint), `peer_name` (host display name on the server),
`sframe` (media encrypted with SFrame; only disabled in development).
- `Display`: `Link with <name>: <path>[ (<remote>)] · RTT … ms · target … kbit/s · loss … % · N
  groups dropped, N recovered` and `Encryption: SFrame|DISABLED (development) · MLS epoch N · safety
  number …`.

### Audio types
| Item | Description |
|---|---|
| `AudioStage` | `Captured` (first sample captured; at the receiver, the sender's converted to its clock), `Processed` (voice processing: NS, AGC, AEC, VAD), `Encoded` (Opus returned the packet), `Encrypted` (SFrame), `Sent` (datagram left), `Received` (arrived and decrypted), `Decoded` (left the jitter buffer and was decoded), `Played` (estimated time it plays, queue and device latency included). `ALL`, `index()`, `label()` (capture, processed, encoded, encrypted, sent, received, decoded, played). |
| `AudioTrack` | `Game` (host's game audio), `Voice` (room voice). `ALL`, `label()` ("game audio", "voice"). |
| `AudioSide` | `Sender` / `Receiver`: which end a timeline was seen from. |
| `AudioTimeline { marks }` | Marks of one audio frame at one end; `mark(stage, at)`, `at(stage)`. |
| `AudioSpan` | Like `SpanStats` for audio stages (µs). |
| `AudioCounters` | Receive counters of a track (jitter-buffer ones, summed over senders): `received`, `played`, `concealed` (PLC, FEC or DRED), `recovered_fec`, `recovered_dred`, `late`, `underruns` (queue emptied mid-sentence), `trimmed` (to lower delay), `stretched` (PLC inserted to raise it), `max_gap_frames`, `jitter_target_ms` and `jitter_p95_ms` (max over senders), `sent` (sender), `device_underruns` (output ran dry and played silence; output is shared, same value in both tracks), `device_overruns` (output queue full, audio lost). `loss_percent()` = concealed / (played + concealed) in %. |
| `AudioTrackSummary { track, spans, total, counters }` | `spans`: consecutive marked stages with samples (sender's at the sender, receiver's at the receiver); `total`: `capture → played` (mouth-to-ear at the receiver). |
| `AvSummary { samples, p50_ms, p95_ms, offset_ms, adjust_ms }` | Game audio/video sync on the guest: |A−V| median and p95, mean signed offset (positive: audio late), adjustment applied to the audio buffer. |
| `AudioSummary { tracks, av, speaking, status }` | Tracks with something measured; |A−V| (guest with game audio only); who speaks now ("host", "guest 2"…); local state (microphone, mode, game muted…). `track(t)`. `Display`: per track `Game audio (capture → played)` / `Voice (mouth-to-ear)`: p50/p95 (N frames) · loss · PLC (concealed minus FEC and DRED) · FEC · DRED · redundancy (frames played from copies) · late · trims · stretches · jitter target (p95), optional `· N sent`, `· output without audio N · overruns N`, then one indented line per span; `|A−V|: … (N samples) · offset … · audio adjustment …`; `Voice: <status> · speaking: <names or nobody>`. |

### `LatencyLedger` (shared in an `Arc`)
Two mutexes (video+input, audio); a poisoned lock is recovered (a panic in another thread does not
invalidate stored marks).
- `new()`, `set_video(text)`: codec and backends shown in the summary.
- `mark(frame_id, stage, at)`: always counts the mark in the totals; a mark for a frame older than
  the window's oldest when the window is full is ignored (a forgotten frame never re-enters); the
  oldest frames leave the window beyond `WINDOW`.
- `timeline(frame_id)`, `timelines()` (oldest to newest).
- `video_pairs_since(next, f)`: passes `f(captured, presented)` for frames from id `next` that have
  both marks, in order, advancing `next`. Stops at the first missing either (not yet presented, or
  capture mark not yet arrived over control); skips it once 30 newer frames exist (a dropped frame is
  never presented and must not stall the sync). Used by the guest's A/V sync.
- `record_drop(stage)`, `record_decode_error()`, `record_cpu_copies(stage, copies)` (0 if the image
  did not go through the CPU), `record_encoded_bytes(bytes)` / `record_encoded_bytes_at(bytes, at)`.
- `record_input_latency(us, queue_us, network_us, inject_us)`, `set_input_counts(applied, dropped)`,
  `set_input_report(report)` (guest: the latency the host reports, takes precedence over local
  samples in `summary().input`; test
  `core::latency_report::the_host_input_report_wins_over_local_samples`).
- Audio: `record_audio(track, side, timeline)`; `set_audio_counters(track, counters)` (playback
  publishes them every half second; keeps the stored `sent`, which only `record_audio_sent` adds);
  `audio_counters(track)`; `set_av(av)`; `set_voice_status(speaking, status)`; `audio_summary()`
  (`None` if nothing measured). A track's total is the receiver's `Captured → Played`; if this end
  only sends, its own `Captured → Sent`. Spans per side come from the stages marked in that side's
  latest timeline; the first side with a span from a stage wins.
- `summary()`: under the lock only the window marks and counters are copied; sorting and
  percentiles happen outside, so the capture, decode and present threads that mark stages are not
  held. Out-of-order marks (two threads mark contiguous stages: the receiver may complete a frame
  before the sender returns from the last `send` and marks `Sent`) count as 0, not discarded. `fps`
  = (n − 1) intervals over the presented span. `bitrate_kbps` excludes the first record's bytes
  (produced before the measured interval). The input block comes from the host report if set, else
  from local samples when any.

### Functions
- `nearest_rank(sorted, percentile) -> u64`: nearest-rank percentile on sorted samples: the value at
  position `ceil(p / 100 × n)` (1-based); 0 with no samples.

## lobby

Waiting room: the signaling connection kept open with the account signed in while not in any room,
to receive invitations, friends' presence and activity, and ask to join a friend's room. Shared by
the desktop app and the Android guest: each maps `LobbyEvent`s to its UI and localizes the texts.

- `SERVER_STATUS_EVERY = 5 s`: how often the server connection state is reported (`Online`).
- `RETRY = 5 s`: wait between a signaling drop and the next attempt.
- Private `TICK = 200 ms`: how often stop and the outbox are checked.
- `LobbyEvent`: `Online { rtt_ms }` (connected, signaling RTT in ms); `Offline(reason)` (signaling
  dropped, retried after `RETRY`); `Signal(SignalMessage)` (a server message: invitation, presence,
  activity, avatar, join or friendship requests, or the error replying to a request);
  `SendFailed(Option<String>)` (an outbox message did not go out: offline `None`, or this error);
  `ProtocolRejected` (server refused the connection over protocol version, arrives before that
  attempt's `Offline`; the app then asks the server's version to tell which side is behind,
  `update::protocol_gap`).
- `run(session, stop, outbox, on_event)`: keeps the lobby open until `stop`, reconnecting after
  `RETRY`. `session` is called again on each attempt (the account token may change). While offline,
  anything queued in `outbox` is discarded with `SendFailed(None)`. Errors are logged at debug
  (`"lobby"`) and reported as `Offline` unless stopping.
- `run_once(session, identity, stop, outbox, on_event) -> Result<(), String>`: one connection on a
  current-thread tokio runtime, until it drops (`Err`) or stop is requested (`Ok`). The server
  closing signaling gives `Err("the server closed the signaling channel")`. On each tick stop is
  read **before** draining the outbox, so whatever was queued before stopping (a join request just
  before closing the lobby) still goes out instead of being silently lost.
