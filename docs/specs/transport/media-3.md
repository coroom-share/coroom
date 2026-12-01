# coroom-transport: media

## media::reassembly

`ReceiverCore`: IO-free receiver logic (reassembly, FEC, deadlines, NACK and reports).

- `new(frame_interval)`, `set_track_interval(track, interval)`: track interval (deadlines of its new
  groups and the max after a `Nack` are multiples of it), clamped to
  [`MIN_TRACK_INTERVAL`, `MAX_TRACK_INTERVAL`] since it comes from the peer.
- `resync(track)`: forgets the track's open groups, unread frames and expected group, so the next
  arriving group is the new base. For when the sender stops sending the track to this receiver and
  resumes later (a guest turning video off): the group counter kept advancing for others and,
  without this, the jump (smaller than `RESET_DISTANCE`) would count as hundreds of lost objects.
  For video also clears the keyframe-request hold.
- `track_interval(track)`, `stats()`, `last_probe()` (last train reported to the sender),
  `pop_frame()` (next ready frame, in order per track), `take_messages()` (pending `Nack`,
  `KeyframeRequest`, `ProbeResult`), `next_timer()` (next `Nack`, deadline or probe timeout),
  `feedback()` (report; drains arrival samples; `ecn_ce` is 0 because quinn 0.11 does not expose CE
  marks to the receiver, see `crate::rate`), `pending_objects()` (reserved source slots across open
  groups), `open_group_count()`.

### media::reassembly::push

- `push(datagram, now, arrival_remote)`: processes a datagram received at `now`; `arrival_remote` is
  `now` in the sender clock. Unparseable → `invalid`. `Track::Probe` → probe accounting (not media,
  not counted as received). Groups below the expected one → `note_late`. An object for a group
  still held but no longer open → `surplus` if it was completed, `late` if it expired.
  More than `RESET_DISTANCE` ahead → track reset. Memory bounds against a malicious sender: when
  the track already has `MAX_OPEN_GROUPS` open groups, first deliver what can advance (an old hole
  used to block the track until the `RESET_DISTANCE` reset, 17 s at 60 fps), then reject new groups
  as invalid; reject unknown-size groups that would exceed `MAX_PENDING_OBJECTS`. Creates up to
  `MAX_PLACEHOLDERS` empty groups for earlier groups with no object, to request them whole. First
  real object of a group fixes count, keyframe flag (keyframe deadline includes
  `KEYFRAME_PACING_INTERVALS` intervals + half an interval since it is paced over them) and records
  one OWD sample (not for nacked groups: resends are not valid OWD samples). Inconsistent count,
  keyframe flag or symbol size → invalid. While the group keeps arriving, missing objects are not
  lost: the deadline extends to `now + interval/2` (≤ 4 intervals from first). Never keeps more
  repair symbols than source objects (more would only waste decoder memory and CPU). Completes
  directly or through FEC, then delivers in order.

### media::reassembly::group

- `GroupState` (private): per-group reassembly state. `nack_grace`: until when anything arriving
  after the first `Nack` cannot be its resend (half an RTT): an object arriving before is the
  jitter-delayed original and counts as arrived by network, not recovered (with 60 ± 20 ms jitter
  the measured loss tripled the real one and the rate controller collapsed). `last_arrival` and
  `spacing` (average gap): pacing spreads the group, and the silence that ends it depends on that
  pace. `quiet_at`: until when the missing tail may still be in flight. `highest` and `hole_at`:
  highest source index received and since when a lower one is missing: that hole is loss once the
  reorder window passes (like RACK in TCP).
  - `keep_until_nack`: the group must not expire before its first `Nack` (a group spread until near
    the end of its deadline would have no time to ask), without exceeding the max.
  - `note_arrival`: records an arrival and recomputes when to ask: after a silence of ~3 spacings
    (the tail; clamp min 3 ms, max interval/2) or, with a hole below what was received, after the
    reorder window (2 spacings; min 2 ms, max interval/4). The minimums yield to the maximums for
    short intervals: at 240 fps (4.17 ms) half an interval is 2.08 ms and a quarter 1.04 ms, and
    `clamp` with min > max panics (from 167 fps for silence and 126 fps for reordering, as soon as a
    packet was missing).
  - `missing()`, `missing_below_highest()` (above the highest may still be in flight).
- `Recent` (private): a resolved group whose source objects may still arrive late (reordering);
  loss is counted when it is forgotten, not when resolved, so what FEC merely anticipated is not
  counted lost. `delivered`: whether it was delivered (late objects for it are `surplus`).
- `finish(state, data, now, stats, how)`: strips the length prefix and marks the group done
  (counting FEC or NACK recovery) or, if the prefix is inconsistent, invalid + expired + dropped.

### media::reassembly::decode

- `complete(...)`: when all sources are present, finishes directly; else once sources + repairs ≥
  count, feeds a `GroupDecoder` (created lazily with all stored, zero-padded sources and repairs;
  later objects pushed incrementally) and finishes on a decoded block.

### media::reassembly::poll

- `poll(now, rtt)`: reports probe trains older than `PROBE_TIMEOUT`. For each open group: at
  `nack_at` (before the deadline, < `MAX_NACKS`), everything not lost has arrived: what is missing
  and FEC does not cover (or failed to decode) is requested; while the group is still arriving only
  the hole below is requested; an empty placeholder requests the whole group (`missing` empty).
  The deadline extends to `now + 1.5 RTT + 5 ms` (≤ `nack_wait`), and a second `Nack` is scheduled
  at `now + 1.25 RTT + 2 ms` in case the resend is also lost. At the deadline the group expires
  (`dropped`; a placeholder counts one lost object) and video requests a keyframe unless one was
  requested within `keyframe_hold` (always if the expired group is a keyframe). Then delivers every
  track, not only those that expired, so an old hole is skipped even if nothing else arrives.
  `rtt` extends the deadline of nacked groups.

### media::reassembly::deliver

- `jump_to_keyframe` (private): if a complete keyframe exists ahead of what is pending, everything
  before it is useless (the decoder restarts at the keyframe): it is dropped without waiting for
  deadlines or `Nack`s and the keyframe is delivered at once.
- `skip_lost` (private): gives up a whole group (a hole nobody will fill), counts it dropped and
  lost and requests a keyframe for video (one per burst, as on deadline expiry).
- `deliver(track, now)`: delivers resolved groups in order. Hole handling: a group with no object;
  if it is within `MAX_PLACEHOLDERS` of the newest the next datagram creates its placeholder (and
  requests it); if older, nobody will create it, so it is lost whole and delivery continues.
  Delivering a video keyframe clears the keyframe hold (the next loss requests one immediately).
- `note_late`: object of an already delivered/dropped group: `surplus` if that group was
  delivered (`Recent::delivered`), `late` otherwise; counted as direct arrival in its `Recent`
  entry if before the nack grace.
- `remember`: keeps `RECENT_GROUPS` and adds the non-arrived objects of forgotten ones to
  `lost_objects`.

### media::reassembly::probe

- `ProbeState` (private): a train of which something arrived (count, received, bytes, first, last).
- `probe_datagram`: validates (count > 0, object < count, ≤ `MAX_OPEN_PROBES` trains, consistent
  count) else `invalid`; reports the train when complete.
- `report_probe(train)`: pushes `ProbeResult` (span µs saturating to u32) and remembers it.

## media::receiver

`MediaReceiver`: media receiver of one connection. `recv_frame` reads datagrams and runs deadlines;
it sends `Nack`, `KeyframeRequest`, `Feedback` (every 50 ms) and `Ping` (every second) on `control`
by itself. `Pong`s arriving on the control stream must be passed to `handle_control`. Methods take
`&self`, but only one task may call `recv_frame` at a time.

- `MediaReceiverConfig { frame_interval }` (default 60 fps): interval that sets the deadlines.
- Lock-free fields: `origin` (copy of the clock origin, which never changes); `offset_us` (last
  sender − local offset in µs, `i64::MIN` while none, read without waiting for the receiver lock by
  the input thread on every packet); `last_pong_us` (last `Pong` in µs since origin, −1 none).
- `new(conn, control, config)`, `last_pong()` (with `Ping`s every second, several seconds without
  `Pong` nor datagrams means a dead path), `set_track_interval`, `resync` (see `ReceiverCore`),
  `stats()`, `dropped()`, `clock_rtt()`, `clock_offset_us()`, `last_probe()`.
- `remote_instant(remote_us)`: local instant of a sender-clock time (`MediaSender::clock_us`) using
  the estimated offset; `None` without offset or if not representable.
- `remote_us(at)`: `at` in the sender clock; `None` without offset. Lets guest input carry its send
  time in the host's clock.

### media::receiver::io

- `handle_control(msg)`: handles `Pong` (records time, updates clock and published offset) and
  `Ping` (answers `Pong`); returns the others.
- `recv_frame()`: next complete frame in per-track order. Waits for a datagram or the next timer
  (feedback, ping, group/probe timers). Datagrams are stamped with their arrival time at quinn, not
  now, so probes and OWD samples keep measuring the path if this task was slow to read. On timers
  uses the larger of QUIC RTT and Ping/Pong RTT (QUIC's takes time to converge at first). Error
  `TransportError::Protocol("receiver state poisoned")` if the lock is poisoned.
- `send_ping()`: a `Ping` now, outside the `PING_INTERVAL` rhythm (to measure RTT before media);
  its `Pong` counts toward `clock_rtt`.
- `send_control(msg)`: sends on the control stream and, for urgent messages (`Nack`,
  `KeyframeRequest`, `Feedback`, per `coroom_proto::control::control_datagram`), a copy in a control
  datagram: if the stream packet is lost QUIC does not resend it until its PTO (60–70 ms with 20 ms
  RTT) and everything behind waits with it. Debug logs "could not send a control message" /
  "could not send a control datagram".
