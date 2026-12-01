# coroom-input: inject (shared state and test sinks)

## inject::PressedKeys

Key and mouse button presses per guest, so several guests can share the system keyboard and mouse.

- `key(guest, code, pressed) -> bool`: notes a key; `true` when it must be written to the system
  (first press or last release). Releasing a key the guest did not hold is ignored.
- `is_held(code)`: whether some guest holds key `code`.
- `button(guest, button, pressed)`: the same for a mouse button.
- `release_guest(guest) -> (keys, buttons)`: removes the presses of `guest`; returns the keys and
  buttons nobody holds any more (those to release in the system).

## inject::KeyRepeat

Key auto-repeat (typematic) for sinks whose system does not repeat injected input (Windows:
`SendInput` writes a press and never repeats it; EI and uinput devices on Linux repeat by
themselves). Like a keyboard: the **last** pressed key repeats, after the initial delay and then at
the rate; releasing it stops the repetition even if others stay held, and pressing another moves the
repetition to it. Modifiers and locks do not repeat (`repeats`). Delay and rate come from the system
(`from_windows_settings`), not a fixed figure.

- `new(delay, interval)`: delay until the first repeat and interval between the next ones.
- `from_windows_settings(delay, speed)`: with the Windows values `SPI_GETKEYBOARDDELAY` (`0..=3`,
  250 ms × (n + 1)) and `SPI_GETKEYBOARDSPEED` (`0..=31`, from about 2.5 to about 30 repeats per
  second, linear). Delay 1 (500 ms) and speed 31 give an interval of about 33 ms.
- `set_timing(delay, interval)`: the system changed them; the key in progress is kept. `timing()`
  returns both.
- `repeats(code)`: whether the evdev key repeats when held: all except modifiers (Shift, Ctrl, Alt,
  Meta) and locks (Caps Lock, Num Lock, Scroll Lock).
- `pressed(code, now)`: the key was just written pressed. The last pressed key is the one that
  repeats, and pressing a modifier or a lock cuts the repetition in progress (A held then Shift does
  not keep writing Shift+A).
- `released(code)`: the key was just released. `clear()`: stop (everything was released or the
  connection changed).
- `due(now)`: the key to repeat at `now`, if any. At most one repeat per call: if the thread was
  late, the next one counts from `now` (late repeats do not pile up). `next()`: when the next repeat
  is due, if a key is repeating.

## inject::PadTracker

`PadTracker` (`Default`: empty): state of the virtual gamepads: who uses each slot, buttons held and
axes away from rest. Kept by the Linux sink to release a guest's gamepads.

- `PadTracker::note(guest, event)`: notes a gamepad event of `guest` (other events are ignored).
- `PadTracker::neutral_events(guest, slot)`: events that return to rest the gamepads `guest` uses
  (or slot `slot`, if given), and clears them. Test `inject::tests::pads::pads_return_to_rest`.
- `PadTracker::forget(slot)`: forget the slot (its gamepad was destroyed). Test
  `inject::tests::pads::a_forgotten_slot_has_nothing_to_release`.

## inject::NullSink

A sink that drops everything and explains why. `NullSink::new(reason)`: `inject` fails with
`Unsupported(reason)` and `assign_gamepad` with `GamepadUnavailable(reason)`; releases succeed;
`describe()` is `no injection ({reason})`.

## inject::RecordingSink

Test sink, public for the tests of other crates: it records everything it receives with its guest.
It clones to keep a copy while the session uses another (the state is shared).

- `Recorded`: `Event { guest, event }`, `ReleaseAll { guest }`, `GamepadAssigned { slot }`,
  `GamepadReleased { slot }`, `RawConnected { slot, vendor, product, hid }` (`hid` false means
  XInput), `RawReport { slot, len }`, `RawDisconnected { slot }`.
- `new()` (also `Default`): empty sink. `log()`: everything received, in order. `len()`, `is_empty()`.
- `events_of(guest)`: events injected for `guest`, in order.
- `assigned_slots()`: slots with a gamepad now; `raw_slots()`: slots with a raw gamepad now.
- `batch_sizes()`: size of each group received by `inject_batch`, in order (the events are also in
  the log, one by one).
- `without_raw()`: like a host that does not recreate raw gamepads (`connect_raw` fails).
- `break_pads(reason)`: like a host that cannot create virtual gamepads (no permission on
  `/dev/uinput`, no driver on Windows): `assign_gamepad` fails with `reason` until `fix_pads()`.
- `break_raw_reports()`: like a raw gamepad the system stops reading: its reports fail.
- `push_output(slot, data)`: simulates an output report of the host driver for the raw gamepad of
  `slot`. `push_rumble(slot, rumble)`: simulates what a host game asks of the motors of `slot`.
- `wait_for(timeout, condition)`: polls until `condition` holds over the log or `timeout` passes;
  returns whether it held.
- `describe()` is `test recorder`; `connect_raw` needs the slot assigned (`NoSuchSlot` otherwise).

## inject::GamepadToKeys

Gamepad-to-keys mapping (`--gamepad-to-keys`): on Windows, the alternative to installing the virtual
gamepad driver (`drivers/windows-vhid`). A fixed profile, the same for every slot (all gamepads type
on the same keyboard):

| Gamepad | Key |
|---|---|
| Left stick (past half) | W, A, S, D |
| D-pad | arrows |
| A | Space |
| B | E |
| X | R |
| Y | F |
| LB | Q |
| RB | Tab |
| LT (past half) | left Shift |
| RT (past half) | left Ctrl |
| Back | Esc |
| Start | Enter |

The right stick, LS, RS and Guide are not mapped. `KEYS_THRESHOLD` (`i16::MAX / 2`) is the stick and
trigger threshold.

- `new(inner)`: wraps the keyboard and mouse sink.
- `key_for_button(button)`: the profile key of a button.
- A gamepad event may produce nothing (buttons without a key, axes that do not cross the threshold,
  connections). A whole group is translated and handed to the inner sink in one call (a gamepad's
  keys leave together). Keys from axes are noted as pressed by `guest` in the inner sink, so
  `release_all` releases them with the rest. `describe()` is `{inner} with gamepads as keys`;
  `connect_raw` fails with `Unsupported("the host turns gamepads into keys (--gamepad-to-keys)")`.

## Tests

`inject/tests*.rs`: `PressedKeys` with two guests, `KeyRepeat` timing (no catch-up, last key wins,
modifiers cut), the default batch counting failures, and `GamepadToKeys` (events without a key count
as applied).
