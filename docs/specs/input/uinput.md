# coroom-input: Linux injection (uinput and the sink)

## inject::linux, uinput

`evdev` 0.13: one device per slot, "coroom Gamepad N", with the vendor/product of the Xbox 360
gamepad (`045e:028e`) and the layout of the `xpad` driver (A, B, X = `BTN_NORTH`, Y = `BTN_WEST`, LB,
RB, Back, Start, Guide, LS, RS; sticks `ABS_X/Y/RX/RY` in ±32767 with Y pointing down; triggers
`ABS_Z/RZ` in 0..255; d-pad `ABS_HAT0X/Y`), so SDL, Steam Input and games recognise it. The gamepad
events of a packet go in **one** `SYN_REPORT` frame per slot: a stick with `X` and `Y` changed reaches
the game as one sample, not two halves.

Rumble like `xpad`'s: force feedback `FF_RUMBLE` (and `FF_GAIN`) through the uinput protocol. The game
uploads effects (`UI_FF_UPLOAD`, answered from the `inject` thread on its next round, every few ms
with gamepads assigned), erases them (`UI_FF_ERASE`) and plays or stops them (`EV_FF` with the id and
the repeat count); `UinputRumble` turns that into the state of the two motors, with the duration of
each effect, and `InputSink::take_rumble` gives the changes for the guest of the slot. If
`/dev/uinput` is not accessible the error explains the udev rule (`UINPUT_HELP`).

- `GAMEPAD_VENDOR` (`0x045e`, Microsoft) and `GAMEPAD_PRODUCT` (`0x028e`, Xbox 360).
- `VirtualPad`: virtual gamepad of a slot: the device, the d-pad state (up, down, left, right), the
  rumble effects the game uploaded, and whether reading its rumble failure was already reported (once
  per gamepad).
  - `service_ff(now)`: serves without blocking what the game sent to the gamepad (uploads and erases,
    which wait for an answer, and plays) and returns the motor state if it changed. The gamepad only
    declares `FF_RUMBLE`, so the kernel refuses other effects; dropping the upload answers the game
    (`UI_END_FF_UPLOAD`). At most `FF_READS` (8) read rounds per call (each reads up to 32 events):
    the rest is read on the next call.
  - `queue(event, out)` appends the evdev events of `event` (no `SYN_REPORT`); `flush(events)` writes
    them as one frame (`evdev` adds the `SYN_REPORT`) and empties the buffer; `emit(event)` writes one
    event in its own frame.
- `FF_EFFECTS_MAX` (16): effects each gamepad may have uploaded at once (those of `ff-memless`,
  `xpad`'s).
- `PadIdentity { name, vendor, product, version }`: identity of a uinput gamepad.
  `PadIdentity::converted(slot)`: the usual one, "coroom Gamepad N" with the Xbox 360 VID/PID.
- `create_gamepad(slot)`: creates the uinput device of the slot.
- `UINPUT_NAME_MAX` (78): bytes that fit in a uinput device name (`UINPUT_MAX_NAME_SIZE` is 80 with
  the final NUL; `evdev` demands one less and panics otherwise).
- `uinput_name(name)`: `name` as a uinput device name: one line, no control characters, cut to
  `UINPUT_NAME_MAX` bytes without splitting a character; an empty name gets a default. The guest
  sends the name (up to 128 characters): as is, a long one used to bring down the `inject` thread.
- `create_gamepad_as(identity)`: creates a uinput device with the `xpad` layout and `identity` (that of
  a guest's XInput gamepad, as is).
- `axis_value(axis, value)`: uinput value of a wire axis (stick Y inverted, triggers to 0..255).

### UinputRumble

State of the motors of a uinput gamepad from the force feedback protocol, without touching the
device (`VirtualPad::service_ff` reads it). Like `ff-memless`, the module of real gamepads: playing
effects add up (saturating) scaled by the gain (`FF_GAIN`); each play waits its `delay` and lasts its
`length` (zero: until stopped) and repeats as many times as `EV_FF` says. Stopping, erasing or the end
of the last play leaves the motors at what the others add up (with none, stopped).

- `upload(id, rumble, length_ms, delay_ms)` (`UI_FF_UPLOAD`): effect `id`, new or replaced, with
  those motors and its schedule in ms (`replay.length`: what each play lasts, zero is until stopped;
  `replay.delay`: the wait before each play). Replacing a playing effect changes what plays without
  restarting it.
- `erase(id)` (`UI_FF_ERASE`): the effect stops existing (and playing).
- `play(id, count, now)` (`EV_FF` with an effect id): plays it `count` times from `now`; zero stops
  it. Playing an unknown effect does nothing.
- `set_gain(gain)` (`EV_FF` with `FF_GAIN`): the gain of every effect (`0xFFFF` at start).
- `current(now)`: what playing effects add up at `now`, removing those that ended.
- `poll(now)`: the motor state at `now` if it changed since last time. `reported()`: the last one
  `poll` gave.

### RawPad and LinuxSink

- `RawPad`: a raw HID gamepad: through UHID when a host driver takes it that way (almost all);
  otherwise as virtual USB so its driver, which only accepts real USB, takes it; and if that cannot be
  done, through UHID on the virtual bus with `hid-generic`.
- `LinuxSink`: libei for keyboard and mouse, uinput for gamepads and UHID or USB for raw HID
  gamepads (a raw slot has no `VirtualPad`). It keeps the slots with a `VirtualPad` carrying a guest
  XInput gamepad's identity, the motor stops of gamepads removed or replaced while vibrating (for the
  next `take_rumble`) and reused scratch buffers (keyboard and mouse events of a group, the typing of
  each `Text`, evdev events of a slot).
  - `new(eis)`: lazy sink: with `eis` it uses the capture's portal session; without it, its own.
    Creating it neither opens the portal nor touches `/dev/uinput`, and releasing without having
    pressed anything needs no EI.
  - `kbm_batch(guest, events)`: a run of keyboard and mouse events of `guest`: those that change
    something in the system per `PressedKeys` leave in one EI frame. Text is resolved with the EI
    keyboard keymap, which must be ready, against what is held so far (a Shift the guest pressed
    earlier in the packet counts); what cannot be typed is not written and counts as applied (nothing
    to retry). Nothing to write when another guest already held the same, or the text cannot be
    typed. If it does not reach the system, the notes are undone in reverse order (a key pressed and
    released in the same group stays as it was). Returns how many were applied (all or none).
  - `retire(slot, pad)`: a gamepad that leaves (or is replaced) with motors running: the guest stops
    them.
  - `pad_batch(guest, slot, events)`: a run of gamepad events of `slot`: one `SYN_REPORT` frame.
    With the gamepad raw, converted events still in flight have nowhere to go.
  - `inject_batch`: consecutive runs of the same class (keyboard and mouse, or one gamepad) leave in
    one frame each, in packet order. `release_all`: everything of the guest in one frame, and each of
    its gamepads to rest in one frame per slot (body in `release_guest`).
  - `connect_raw` (body in `replace_with_raw`): the converted gamepad is removed only once the raw one exists; a host driver that
    only accepts real USB and fails as virtual USB is explained.
  - `replace_eis`: the previous portal session closes with its capture (and its devices release what
    is held): it connects to the new one at once, without waiting for the next event.
  - `describe()`: `libei (RemoteDesktop portal), uinput and UHID`.

## Tests

`inject/linux/tests*.rs`: the pointer on the right monitor with two side by side (by `mapping_id`,
by position, and the inexact first region); window positions turning into motion; a host pointer
moved by a game is followed after a pause; each absolute position carries its relative step without
accumulating rounding; a stale capture cursor is ignored while moving; a batch with a missing device
writes nothing; axes follow the `xpad` layout; the sink is lazy; `UinputRumble` lengths, delays,
repeats, replacement, erase, saturation and gain. Ignored tests that need `/dev/uinput`: a real
uinput gamepad turns the rumble a game plays (the guest's `EvdevMotors` in another thread, since the
upload waits for an answer) into motor state, survives the longest guest name and looks like an Xbox
360 controller.
