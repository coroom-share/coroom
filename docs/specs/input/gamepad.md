# coroom-input: gamepad

## gamepad

Guest gamepads. On the desktop a `gilrs` thread waits on the gamepads themselves (see
[gamepad-desktop](gamepad-desktop.md)); on Android `android::AndroidPads` feeds the same pieces with
the gamepads the app passes. This module holds what both share: the link to the session, the gamepad
choice, the axis values and filter, the host outputs and the rumble.

- One gamepad goes to the slot the host assigned to this guest: the one the guest chose
  (`PadChoice::Pad`) or, in automatic mode, a choice without doubt (`pick_or_ask`). Gamepads may be
  plugged and unplugged at any time; connection, disconnection and slot changes are announced with
  `GamepadConnected`/`GamepadDisconnected`.
- **Converted**: buttons per event (at once), axes at most at 1000 Hz (`PERIOD`) and only when they
  change by more than `AXIS_EPSILON`, with a minimal dead zone (`AXIS_DEADZONE`) on top of the
  `gilrs` filters, in the Xbox vocabulary.
- **As is** (raw): when the gamepad enters the slot it is declared (`PadData::Device`): HID when it
  can be read raw (`hidraw` on Linux, `hidapi` on Windows) with its descriptor and feature reports;
  XInput when it is a wired Xbox (`xpad` or `xusb22`); otherwise converted, with the reason. When the
  host accepts it (`GamepadMode`, `PadLink::raw`), every report goes as is and the converted events
  stop; host output reports (rumble, lights) are written to the gamepad (`PadOutputs`).
- **Rumble** of gamepads that are not raw HID (converted and wired Xbox): the host sends the state of
  both motors (`GamepadRumble`, `PadLink::rumble`) and `PadRumble` applies it to the gamepad of the
  slot. A raw gamepad gets nothing written: its rumble arrives in its output reports. A gamepad that
  does not vibrate is reported once. Changing gamepad or slot, switching to raw or finishing stops
  the motors.

### PadLink

What gamepad capture needs from the session (`Send + Sync`):

- `event(event)`: sends a converted event.
- `event_at(event, at)`: sends a converted event that happened at `at` (when the system read the
  gamepad), so the capture → send stage is measured from there. Default: `event`.
- `pad(data)`: sends raw gamepad data.
- `raw(slot)`: whether the host has the gamepad of `slot` as is (`GamepadMode`). `unplugged(slot)`:
  the gamepad in use was unplugged (not a new choice); default nothing.
- `answered(slot)`: whether the host already answered the last declaration (`PadData::Device`) of
  the gamepad of `slot` with its mode. Until then the declaration is repeated every `DECLARE_RETRY`:
  it is lost when it leaves before the input channel is open or while it reopens.
- `outputs()`: host output reports since the last call, as slot and bytes.
- `rumble(slot)`: what the host currently wants from the motors of the gamepad of `slot` (the last
  `GamepadRumble`; without one, or on another connection, `Rumble::OFF`).

`NoLink` is the link of a capture outside a room (the controller settings): it sends nothing, the
host never has a gamepad raw and asks for nothing. With it and no slot, `GamepadCapture` only lists
what it sees (`seen()`, `pads()`, `pressed()`), scanning every `HID_SCAN`.

### Identity, choice and kind

- `PadKey { vendor, product, name }`: a physical gamepad as it is recognised (VID, PID, name).
- `PadChoice::{Auto (default), Pad(PadKey)}`: which gamepad to send. `Pad` is that gamepad; if it is
  not connected, none. `Auto`: on the desktop, the only connected gamepad; with several, or with one
  that does not look like a gamepad, none until the guest chooses, and the one in use stays even if
  another connects. On Android, the last connected (and when it leaves, the previous one still
  connected).
- `PadKind::{Hid (readable raw), XInput (wired Xbox), Converted(PadNote)}`: how a connected gamepad
  could go as is (`PadNote` re-exported from `proto::input`).
- `PadLooks::{Gamepad, Joystick, NotAPad}` (ordered: `Gamepad` < `Joystick`): what a device listed
  as a gamepad looks like. Linux lists as a joystick anything with a button and two axes, including
  keyboards and mice (an interface with media keys and a volume axis, a mouse with absolute axes):
  automatic mode never sends one of those. `from_codes(codes, mapped)` decides by the evdev button
  and key codes the device declares and by whether it has an SDL mapping (`mapped`: someone
  described it as a gamepad): `Gamepad` if mapped or it declares gamepad buttons
  (`BTN_GAMEPAD`…`BTN_THUMBR`, `0x130..=0x13e`) without being a keyboard or a mouse; `NotAPad` if it
  is a keyboard (20 or more key codes below `BTN_MISC`), has mouse buttons (`0x110..=0x117`) or has no
  joystick or gamepad button; otherwise `Joystick` (joystick buttons `0x120..=0x12f` or wheel gear
  buttons `0x150..=0x151`: a wheel or a flight stick).
- `ConnectedPad { key, looks, kind, active }`: a gamepad connected to the guest machine; `active`
  says whether it is the one going to the slot.

### Timing and values

- `DECLARE_RETRY` (500 ms): how often the slot gamepad declaration repeats while unanswered.
- `PERIOD` (1 ms): minimum interval between two axis sends (1000 Hz); buttons never wait.
- `IDLE_POLL` (5 ms): without events, how often the thread checks the slot, the choice and host
  outputs (rumble, lights).
- `AXIS_DEADZONE` (0.02 of the travel) and `AXIS_EPSILON` (64 `i16` units).
- `stick_value(value)`: `i16` value of a stick (`-1..=1`) with the dead zone; non-finite is 0.
- `trigger_value(value)`: `i16` value of a trigger (`0..=1`); non-finite is 0.

### AxisFilter

Pending and sent axes: only changed ones go out. It allocates nothing: one slot per axis in the
order of `GamepadAxis::ALL`.

- `set(axis, value)` / `set_at(axis, value, at)`: note the last value of an axis, read now or at
  `at`; the time of the first pending value is kept (the sample that started the motion).
- `has_pending()`: whether some axis is pending.
- `drain_changed(f)`: walks and empties the axes changed since the last send, with the time each
  arrived; rest (0) always goes if it was not sent. `take_changed()` returns them in a vector.
- `reset()`: forget what was sent (the gamepad changes slot or disconnects).

### Choosing

- `pick_index(choice, connected)` (crate): index in `connected` (connection order) of the gamepad for
  `choice`. Automatic: the last connected that looks like a gamepad; failing that, the last of the
  other game devices; never a `NotAPad` (that only goes when chosen on purpose).
- `pick_or_ask(choice, connected, current)`: like `pick_index`, but automatic mode only picks
  without doubt: the gamepad already in use (`current`) while it stays connected, or the only
  connected one that looks like a gamepad. With two or more, or only doubtful devices, none: the
  guest chooses (in the room, with a click or by pressing a button on the one they want).
- `is_xinput_path(path)`: whether `path` is a HID collection Windows marks as an XInput gamepad
  (`…&IG_00#…`, the documented mark). It only says XInput sees that gamepad: whether the collection
  is the real gamepad or a copy is decided by its parent device (`hidwin`).
- `report()`: for diagnostics, the gamepad HID interfaces connected, who publishes each and how the
  gamepad would go (only on Windows, where an XInput gamepad has a HID copy that is not itself).
- `controllers_readable()` (`readable.rs`): on Linux, `Err` naming the event nodes udev marks as
  joysticks (`ID_INPUT_JOYSTICK=1`) that cannot be opened; elsewhere `Ok`.
- `usb_name(manufacturer, product)`: the name of a USB gamepad as Linux builds it (`usbhid_probe`):
  manufacturer and product separated by a space, or whichever exists. Windows gives them apart.

### Outputs

- `OutputWriter` (`Send`): where the guest writes host output reports (the raw gamepad, a fake in
  tests). `write_output(data)`: `data[0]` is the report id, 0 if the descriptor has none.
- `PadOutputs::new(writer, summary, name, help)`: host output reports (rumble, lights) for the raw gamepad of
  a slot, up to the physical gamepad. `deliver(slot, outputs)` writes those of `slot` (others are
  dropped: the gamepad changed slot in between), each with the size its descriptor declares
  (`HidSummary::fit_output`; empty ones are dropped). A failure is reported once per gamepad with
  `help`. `counts()` gives written and failed; `warned()` whether the warning was given.

### Rumble

- `Motors`: rumble motors of a guest gamepad (`EvdevMotors` on Linux, `GilrsMotors` elsewhere, a fake
  in tests). `set(rumble)` holds until the next call; `Rumble::OFF` stops them.
- `PadRumble::new(name, help)`: the rumble the host asks for the gamepad of a slot. `deliver(motors,
  rumble)` applies the state only when it changes (if several came in between, the last wins); a
  failure leaves nothing applied (the next change retries) and is reported once. `stop(motors)` stops
  the motors if they were turning (the gamepad leaves the slot or the session ends). `forget()`
  forgets the applied state without touching the motors (the gamepad came back on another node).
  `current()`, `counts()` (applied and failed) and `warned()`.

## gamepad::seen

Every controller the guest machine shows, with the reason when it is not used. The list feeds the
log and the controller screen.

- `PadBus::{Usb, Bluetooth, Unknown}`; `from_code(bus)` reads the Linux bus code (3 USB, 5
  Bluetooth). `PadSource::{System, Hid}`: listed by the system gamepad API (`gilrs`) or found by the
  HID scan.
- `Rejection`: why a seen controller is not used. `NotAPad` (a keyboard, mouse or other device the
  system lists), `NeedsChoice` (a joystick or wheel: only when chosen by hand), `ReadOverHid` (the
  same gamepad is read directly over HID), `NotListed` (a HID gamepad collection the system API does
  not list: nothing reads it), `Virtual` (built by another driver or program), `NoRawCollection` (no
  readable descriptor), `CannotOpen` (another program holds it). `Display` gives the log sentence;
  the UI translates by variant.
- `SeenState::{Active, Ready, Rejected(Rejection)}` and `SeenPad { key, bus, source, state,
  last_input }`: `last_input` is when a button or axis of that device last moved, refreshed at most
  every 250 ms, so the UI can tell "seen but nothing arrives" (for example, input given only to the
  focused window) from "working"; `None` if nothing moved yet.
- `hear(heard, source, now, refresh)`: notes input from `source`; `true` when the list changed (a
  new device, or the last time is older than `refresh`).
- `RawAccess::{Open, Refused, Missing, Unprobed}` and `HidController { id, key, bus, from_device,
  access }`: a HID gamepad collection as the platform scan gives it; `id` is the hash of its path and
  only the directly read family is probed.
- `assess(hid, listed)`: the seen list, system entries first (in `listed` order) and then HID ones.
  A directly read gamepad that opens is `Ready` and the system entry with the same VID and PID steps
  aside (`ReadOverHid`); one that does not open carries its reason and the system entry stays. Any
  other HID controller appears only when the system does not list its VID and PID (`NotListed`).
  `Assessed { pad, origin }` keeps where each entry came from: `Origin` is `Listed(index)` (index
  into `listed`) or `Direct(id)` (the `HidController` id). `Assessed::usable` says whether it can go
  to a slot: not a rejected direct entry nor a system entry read over HID (tests in
  `gamepad::seen::tests`: `a_dualsense_the_system_does_not_list_is_read_over_hid`,
  `the_system_entry_of_a_dualsense_read_over_hid_steps_aside`).

Tests (`gamepad/seen/tests.rs`): a directly read gamepad the system misses, the system entry stepping
aside, each failure reason, other HID controllers, system devices that are not gamepads, a
sentence for every rejection, and input noted at most once per refresh.

## gamepad::dualsense

The DualSense family (`VENDOR` `054c`, `PRODUCTS` `0ce6` and `0df2`; `is_dualsense`) is read from
its HID reports, so it needs neither the system gamepad API nor window focus.

- `PadState { buttons, axes }`: the converted state, buttons as bits in `GamepadButton::ALL` order
  and axes in `GamepadAxis::ALL` order; `pressed(button)`, `axis(axis)`.
- `PadState::decode(bus, report)`: over USB, report `0x01` (sticks, triggers, a counter, then three
  button bytes); over Bluetooth (`BUS_BLUETOOTH`), the full report `0x31` (the USB layout one byte
  later) or the short report `0x01` (sticks, three button bytes, then triggers). The hat is the low
  nibble of the first button byte (0 up, clockwise, 8 at rest; above 8 the report is refused).
  Cross, circle, square and triangle are A, B, X and Y; create and options are Back and Start.
  Sticks go through `stick_value` with up positive, triggers through `trigger_value`. Unknown or
  short reports give `None`.
- `changes(slot, next, out)`: the events that take this state to `next`, only what changed.

Tests (`gamepad/dualsense/tests.rs`), with reports built from the layout: rest, a USB report with
buttons, hat, sticks and triggers, both Bluetooth reports, refused reports and the events of a change.

## gamepad::evdev_motors (Linux)

`EvdevMotors::new(node)`: the motors of a gamepad through its `/dev/input/event*` node (the one
`gilrs` gives, no search): an endless `FF_RUMBLE` effect (`length` 0, like SDL's infinity) updated on
every change and stopped with `Rumble::OFF`. The node is opened for writing on the first rumble (a
gamepad that never vibrates is never opened); dropping it erases the effect, and if the program dies
the kernel erases the node's effects on close. Changing a playing effect applies at once
(`ff-memless` restarts it with the new values). With the node in a bad state (unplugged, no
permission) the next change starts over. `node()` gives the node; `follow(node)` drops the effect
of the old node when the slot gamepad came back on another one. A node that is not a gamepad, or has
no force feedback, fails without writing anything.
