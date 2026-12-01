# coroom-input: send

## send

Sending the guest's input: batch, encrypt and send, with the full state in every packet.

`InputSender` has an `input` thread that receives events with their instant and keeps the guest's
`InputState` (what is held and what accumulated). Everything leaves through **datagrams** as an
`InputPacket` (`coroom_proto::input`), with the events in order and the state as it stands after
them:

- A **state change** (key, button, wheel, text, a gamepad connecting, `InputEvent::ReleaseAll`: every
  event that is not continuous) leaves at once, with any motion before it in the same packet (a click
  never overtakes the motion before it). It is an **edge**: it is **repeated** in the following
  datagrams (in front of what is new, with its sequence number in `edge_seq`) until it went out in as
  many datagrams as the state after a change (its own and those of `REPEATS`) and the last `REPEATS`
  deadline passed. The host applies each number once and in order, so a press and its release that
  were both in lost datagrams still arrive (the state alone would show nothing happened). If a full
  datagram leaves no room, the oldest edges stop repeating first (at most `MAX_EDGE_REPEATS` places
  are reserved).
- **Text** without a physical key (`InputEvent::Text`) is not in the state: its repeats are the only
  thing that recovers it.
- **Motion** (mouse and axes) is batched for at most `BATCH_INTERVAL` (≤ 1000 datagrams/s); the first
  one after a pause leaves at once. Inside the packet each `MouseMove` is kept (the host injects them
  all, in order); absolute positions and axes keep the last value. Past `MAX_EVENTS` events, relative
  motions are added to the last one.
- After a state change, if no other packet leaves, the state is **repeated** at the `REPEATS`
  deadlines: losing a key's datagram does not leave it stuck or unpressed, the host fixes it with the
  state of the next (`InputState::diff`). Then, while nothing leaves, the state keeps repeating every
  `KEEPALIVE_PRESSED` if something is held (a burst of losses that takes a release and its repeats
  leaves nothing stuck longer than that) and every `KEEPALIVE_IDLE` if not (a sign of life: the host
  releases what a guest it knows nothing about holds after `STALE_AFTER`).
- **Raw gamepads** (`PadData`): the declaration (`PadData::Device`) goes on the reliable stream (its
  descriptor does not fit in a datagram); HID reports (`PadData::Report`) go with the motion, all in
  order (a report may be the only press of a button), up to `MAX_PADS` or `MAX_PAD_DATAGRAM_BYTES`
  per datagram. The last report of each slot is **repeated** at the `REPORT_REPEATS` deadlines
  after the newest report when no newer one arrives: a gamepad that only reports on change does not
  lose a release to one lost datagram (the guest's 100 ms resend is the backstop), and one that
  reports every few milliseconds is never repeated (the next report repairs it). A slot that
  disconnects is forgotten.

Every packet carries `sent_us`, the time of its first event on the host clock
(`InputLink::remote_clock_us`; 0 means "no time", so a real 0 is sent as 1 µs), and `queued_us`, how
long that event waited here before leaving: the host measures each stage that way. It is encrypted
with `InputCipher` (each channel with its own channel id and sequence) and leaves through the
`InputLink` the session provides (the QUIC connection).

### Items

- `BATCH_INTERVAL` (1 ms): minimum interval between two motion datagrams.
- `REPEATS` (3, 8 and 20 ms): deadlines, from when the last state change left, at which the state is
  repeated if no other packet left: they cover an isolated loss and a short burst without waiting for
  the next motion.
- `REPORT_REPEATS` (6 and 20 ms): deadlines, from the newest raw report, at which the last report
  of each slot is sent again if no newer one arrived.
- `MAX_EDGE_REPEATS` (`MAX_EVENTS / 2`): repeated edges a datagram reserves room for, at most (new
  events always fit).
- `MAX_PAD_DATAGRAM_BYTES` (800): gamepad report bytes per datagram, at most (with the state and the
  rest, below the MTU).
- `InputLink` (`Send + Sync`): where input leaves (the session implements it on its connection).
  `send_datagram(datagram)`: input header and sealed bytes. `send_stream(frame)`: one frame on the
  input stream (`length ‖ sealed`). `remote_clock_us(at)`: `at` in µs of the host clock, if the
  offset is known yet.
- `SenderStats` and `SenderSnapshot { events, datagrams, repeats, messages, bytes, merged, errors }`:
  sender counters (events sent; datagrams with events, reports or only the state; datagrams that only
  repeat the state; stream messages, i.e. gamepad declarations; bytes sent, headers and tags
  included; relative motions added to another for lack of room; failed sends). `snapshot()`.
- `InputSender`:
  - `spawn(link, cipher)`: starts the `input` thread over `link` with the guest-side keys of `cipher`.
  - `send(event)`: an event that happened now. `send_at(event, at)`: one that happened at `at`.
  - `send_pad(pad)`: raw gamepad data (the declaration on the stream, reports by datagram).
  - `stats()`: counters (for the overlay). `stop()`: sends what is pending and stops the thread (also
    on drop).

### Internals

- `Item::{Event, Pad}`: what reaches the `input` thread.
- `Batch`: what is pending for the next datagram: whether there is a state change (it leaves now), the
  places kept for repeated edges. `clear()` empties it keeping its vectors' memory (the next one does
  not allocate); `pads_full(len)`: one more report of `len` bytes no longer fits; `events_full()`: one
  more event that does not merge no longer fits; `push(event, at, stats)` adds an event already applied
  to the state: continuous ones merge with the last of their class, the rest mark the packet urgent;
  `false` when it did not fit (send first).
- `Worker`: the plain packet, serialised here without allocating; the header and sealed datagram,
  handed to the link as is (one allocation per datagram) and allocated again with the same capacity;
  the last state change and how many packets left since (each carries the state, so it counts as a
  repeat; the change's own packet does not); when the last datagram left (for the keepalive); the
  edges still repeating (oldest first: event, datagrams it went out in, when it first left; those
  not yet sent are in the batch) and the sequence number of the first; the reused list of events of
  the datagram.
  - `send_batch(batch, now)`: sends what is pending (or only the state) as one datagram. Edges already
    sent go first, repeated; if they do not all fit, the oldest stop repeating. Each edge counts one
    more datagram even when sending failed (it counts as lost). Repeats are counted from when the
    change left, not from when it happened: if the thread was late they do not all leave in a row.
  - `send_message(pads)`: declares a gamepad on the stream.
  - `accept(batch, at, item)`: puts `item` in the batch, sending first if it does not fit; a state
    change restarts the repeats. After a long silence the first motion leaves at once, and whatever is
    already queued goes in the same packet.
  - `next_repeat()`, `next_keepalive()` (`KEEPALIVE_PRESSED` since the last datagram if something is
    held, `KEEPALIVE_IDLE` otherwise; never before the first datagram) and `next_resend()` (the first
    of both).
- `PendingEdge::done(now)`: it went out in as many datagrams as the state after a change and the last
  `REPEATS` deadline passed.
- `fine_timers()`: asks the system for 1 ms timers, once per process. The `REPEATS` deadlines are 3, 8
  and 20 ms and Windows's scheduler clock runs at 15.6 ms by default: without this the thread's wait
  (`recv_timeout`) stretched to that and the 8 ms repeat left at 23. Windows 11 ignores the request if
  the process has no window (or it is hidden) unless it opts out of that throttling with
  `ProcessPowerThrottling`. The transport asks the same when opening its socket; it is asked here too
  so as not to depend on that order (and so the crate's tests measure the real thing).

### Tests

`send/tests*.rs` capture datagrams and open them checking key, channel and consecutive sequence:
motion at 1000 Hz is batched and a key leaves at once with the state (the moves `1, 2, 3…` arrive in
order even if some are added together: the sum after each received one is `n(n+1)/2` with growing
`n`; at most 1000 packets/s); a state change is repeated at its deadlines when nothing else leaves, with its
event again in each repeat; a press and its release go out whole, numbered, in every datagram of
their repeats; texts repeat with their numbers (each number is always the same character, the texts of a packet are
consecutive); the state is kept alive every `KEEPALIVE_PRESSED` while a key is held and, after the
release and its three repeats, nothing until `KEEPALIVE_IDLE`; a gamepad declaration goes on the
stream and reports by datagram; a lone report is repeated at its deadlines and a
stream of reports every 2 ms adds almost no datagram, the newest report always last; absolute positions and axes keep the last value. Speed-dependent
thresholds use `timing_assert!` next to a functional minimum.
