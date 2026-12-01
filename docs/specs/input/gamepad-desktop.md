# coroom-input: gamepad (desktop)

## gamepad::desktop

The `gamepads` thread with `gilrs` and the raw gamepads of the desktop guest (not on Android: `gilrs`
has no backend there; the app passes gamepads to `android`).

The thread blocks in `gilrs` (`epoll` over the devices on Linux) and wakes with every event: a
button leaves at once, stamped with the time the system read the gamepad (`PadLink::event_at`), so
the capture → send stage includes sampling. Axes accumulate and leave at most at 1000 Hz
(`PERIOD`). Without events the thread checks every `IDLE_POLL` the slot, the choice and host
outputs. Which gamepad goes to the slot is computed only when one connects or disconnects or the
choice changes, and the loop does not allocate.

### Public items

- `MAPPINGS`: SDL mappings the `gilrs` database lacks for Linux. 8BitDo Ultimate 2 in PC mode
  (`2dc8:6012`, `hid-generic`): the Windows mapping of the SDL database with buttons and axes in evdev
  order (right stick on `ABS_Z`/`ABS_RZ`, triggers on `ABS_GAS`/`ABS_BRAKE`), as `evtest` shows.
- `RESEND` (100 ms): the last raw report is sent again when no new one arrives, in case the datagram
  that released a button was lost.
- `button(button)`: wire button of a `gilrs` button (triggers go as axes). `axis(axis)`: wire axis of
  a `gilrs` axis.
- `GamepadCapture::spawn(link, choice)`: starts the thread; events and raw data leave through `link`
  (from that thread and from each raw gamepad thread). An error if the thread cannot be created.
- `pressed()`: the last gamepad where a button was pressed, with a counter that grows with each press
  (to choose a gamepad by pressing a button on it).
- `error()`: why this machine's gamepads cannot be read, if the thread could not open them (the list
  of `pads()` stays empty and it is not because none is connected).
- `set_slot(slot)`: slot assigned by the host (`None`: no gamepad).
- `set_paused(paused)`: while paused the gamepad stays declared in its slot (the host does not see it
  disconnect, which confuses some games) but nothing touched is sent: on pause the converted state
  returns to rest (buttons released, axes centred) and raw stops sending reports; on resume the
  state of that moment is sent (buttons held and axes, the rest centred).
- `set_choice(choice)`: which gamepad to send; a generation counter grows with each call so the
  thread only looks at the choice when it changes.
- `pads()`: gamepads connected now, for the UI.
- `set_focused(focused)`: whether the guest window has focus. Where the system gamepad API gives input
  only to the focused window (`NEEDS_FOCUS`: Windows.Gaming.Input), its last reading freezes on focus
  loss and a held button would stay held on the host; so a system gamepad in the slot rests while the
  window is unfocused, like a pause, and on focus the state of that moment is sent. A gamepad read
  over HID keeps going, and so does its raw reading. `rests(paused, focused, needs_focus,
  system_pad)` decides it.
- **XInput without focus (Windows)**: an Xbox-class gamepad in the slot (`GamepadTransport::XInput`)
  is also read with `XInputGetState` on its own thread (`xinput-gamepad`, `xinput_poll.rs`), every
  `X_POLL` (4 ms), so it keeps going while Coroom is not the active window. XInput has no link to
  the system pad, so the user index (0 to 3) is: the only one connected, or, with several, the one
  whose packet number changed in the same moment as the system pad sent an event (`x_user`); until
  then the system pad is used as before. Unconnected indices are probed once per `X_PROBE` (1 s),
  because asking an empty index is slow. While the thread reads (`XShared::reading`), events of the
  system pad are skipped, the pad does not rest for focus, and a pause releases everything once
  (`pause_events`). Readings become events by difference (`x_changes`: bits `X_BUTTONS`, sticks and
  triggers through `stick_value` / `trigger_value`, up positive as in the system API). Rumble still
  goes through `gilrs`.
- `seen()`: every controller seen, with its state and the reason when it is not used (`SeenPad`).
- `rescan()`: detect again: the next round scans, probes every collection again and logs the list.
- Dropping it stops the thread; the motors stop (the effect is released and erased before `gilrs`).
- `GilrsMotors`: the motors of a `gilrs` gamepad: one two-motor effect replaced on every change
  (`gilrs` mixes it and sends it to the gamepad every 50 ms; the new one starts in the same round the
  old one is dropped). Without an effect the motors stop.
- `GILRS_FORCE_FEEDBACK`: whether `gilrs` drives the motors with its force feedback. Not on Linux:
  its server sends the state every 50 ms, zeros included, to every gamepad that vibrates, and would
  overwrite the rumble that a raw gamepad gets in its output reports; there `EvdevMotors` drives
  them. On Windows `gilrs` (Windows.Gaming.Input) refreshes it every 50 ms.

### Event time

`instant_of(time)`: the `Instant` of a `gilrs` event time (the system time when the gamepad was
read): now minus the elapsed time. A future time (adjusted clock) is not moved ahead.

### Looks

On Linux a device's looks come from the button and key codes its `evdev` node declares and whether it
has an SDL mapping; if the node cannot be read it counts as a gamepad. Elsewhere what the system
lists already are gamepads: on Windows `gilrs` lists every `RawGameController` (wheels and sticks
included) and gives a null identifier to those the system recognises as a gamepad
(`Windows.Gaming.Input.Gamepad`).

### Raw platform

`platform` gives the raw gamepad of each system with the same shape: `Info`, `Device`, `find`,
`is_xinput`, `open`, `snapshot`, on Windows `controllers`, plus `NO_ACCESS` (the `PadNote` of a pad that cannot be opened: `NoPermission` on Linux, `HeldElsewhere` on Windows),
`WRITE_HELP` (what to check when it refuses output reports) and, on Windows, `RUMBLE_HELP` (only Xbox
and compatible gamepads vibrate that way; with another, try "As is"). On Linux it is `hidraw` (the
arrivals and departures diagnostics come from `gilrs` through `evdev`); on Windows `hidwin`.

### Slot rumble

`SlotMotors` keeps the rumble state of the slot gamepad and what moves its motors on each system.
`deliver` applies the host request when it changed; a disconnected gamepad has no motors (the kernel
already dropped the effects) and one that came back on another node starts with nothing applied.
`slot_rumble(link, slot, raw)`: what the motors of the slot gamepad must have: the host request,
except for a raw HID gamepad (its rumble arrives in its output reports and nothing is written to it).
A gamepad that switches to raw while vibrating is stopped once and never written again.

### Raw reading

- `RawPad`: the slot gamepad sent raw by the `raw-gamepad` thread: its output reports (only HID that
  could be opened), whether it is HID (the converted path goes quiet when the host has it raw), its
  declaration (repeated while unanswered) and whether the raw thread stopped reading (a read error:
  it must be declared converted again, or it stays mute with the host waiting for reports).
- `RAW_DIED`: reason for a gamepad whose raw reading broke. `RAW_RETRIES` (2): times a gamepad whose
  reading broke is reopened raw before leaving it converted (until it disconnects, or the slot or the
  choice change).
- `HID_SCAN` (2 s): how often HID collections are listed for diagnostics (`COROOM_HID_TRACE`);
  arrivals and departures are logged even when `gilrs` does not report them.
- `declare_converted(link, slot, key, note)`: declares the gamepad as converted only, with the
  note's wire text (`RawBroke` when the raw thread does not start or dies). `declare(...)`: declares the slot gamepad and, when it is readable HID, starts its raw
  thread; without a thread nobody reads it raw, so it goes converted and says so.
- `raw_loop`: the `raw-gamepad` thread reads the feature reports, declares the gamepad and passes each
  input report as is while the host keeps it raw and it is not paused (the host keeps the last one;
  on resume the current one goes). The last report repeats every `RESEND` without new ones (also
  after resuming, at the latest one `RESEND` later).
- `kind_of(key)`: classifies a connected gamepad for the UI.
- A gamepad found by the HID scan has no `gilrs` events: while the host does not keep it raw,
  `raw_loop` decodes each report (`dualsense::PadState`) and sends the changes as converted events;
  while paused or raw the decoded state returns to rest, so the first report afterwards sends what
  is held. `RawFlags` carries the stop and pause flags and the declaration to the thread.

### Seen controllers

`Source::{Gilrs(id), Direct(id)}` names a gamepad of the system API or one found by the HID scan.
A `gilrs` disconnection of the announced gamepad sets `Worker::unplugged`; the next `announce`
calls `PadLink::unplugged(old_slot)` (a new choice does not).
`Worker::scan` runs at start, on every `gilrs` connection or disconnection, when raw reading breaks,
on `rescan()`, and every `HID_SCAN` while no gamepad is in the slot (never while one is, so the hot
loop does not enumerate devices). It lists the HID gamepad collections (`controllers`; only on
Windows, where the system API may miss a gamepad or stop reading without focus), runs `assess` and
rebuilds the connected list from the usable entries. Input from a system gamepad is noted (`hear`) and published with the list; a device read over HID
is noted only while it is in the slot (`Active`). Every change of the list is logged with one
`controller seen` line per controller (name, VID, PID, bus, source, accepted, reason), or
`no controller seen` when there is none. Limits: a directly read gamepad cannot be chosen by
pressing a button before it is in the slot, and has no converted rumble (raw, its rumble arrives in
output reports).

### The loop (`worker::run` and `Worker`)

`run` builds `gilrs` (with `MAPPINGS`; on a platform without a backend it keeps `gilrs`'s dummy and
reports why) and calls `Worker::round` until stopped. `Worker` holds the loop state; its fields are
declared so the motors drop first and `gilrs` last. State: what was announced to the host (slot and gamepad); the chosen gamepad, recomputed only on
connection changes or a new choice; the slot rumble; raw read failures and whether the next
announcement comes from one; the paused flag; the HID collections seen in the last scan. Each round (`round`, with `drain_events`, `note_event`, `trace_hid`, `scan`, `reannounce`, `apply_pause`,
`publish_pads` and `periodic`):

1. Wait on the gamepads: a button wakes at once; with pending axes, until they are due; otherwise
   until the next slot and outputs check.
2. Note the last gamepad with a pressed button (to choose by pressing).
3. A broken raw reading is announced again: raw once more and, if it keeps breaking, converted.
4. Diagnostics: HID collection arrivals and departures. The seen list, when a scan is due.
5. Which gamepad goes to which slot; a real change (another gamepad, another slot) resets the retry
   count. A gamepad leaving the slot stops its motors.
6. Pause: the gamepad stays in its slot at rest; on resume, what is held.
7. The declaration again while the host has not answered it.
8. Host rumble and lights only with a raw gamepad, not every round; the rumble of non-raw gamepads at
   the same pace (it arrives as state, so a gamepad entering a slot while the game vibrates vibrates).
9. Axes at most at 1000 Hz, each with the time it arrived.

### Tests

`gamepad/desktop/tests.rs`: event time, pause and resume (rest without disconnecting, then the held
state), and slot rumble (converted or wired Xbox get the host request; HID the host did not accept
raw goes converted; switching to raw while vibrating stops once; a gamepad entering raw gets nothing;
`gilrs` force feedback is off on Linux), when a gamepad rests for focus, and a capture over `NoLink` that lists controllers with
no gamepad active. `gamepad/desktop/tests/xinput.rs` (runs everywhere): every XInput bit is one
button, readings become only what changed, which user index is chosen, a reading pad does not rest.
