# coroom-input: inject

## inject

Injection of input on the host: the `InputSink` trait and its backends.

The session (`coroom-session`) has already checked permissions, slot and pause before calling
`InputSink::inject`; the sink only translates and writes. Several guests share the system keyboard
and mouse, so presses are counted per guest (`PressedKeys`): a key is released in the system when
the last guest holding it releases it, and `InputSink::release_all` releases only that guest's.
Gamepads are one device per slot (`assign_gamepad` / `release_gamepad`). A **raw** gamepad
(`connect_raw`) replaces the slot gamepad with one identical to the guest's (UHID or uinput with its
identity on Linux); a sink that cannot do it refuses and the session keeps the converted one. What
the system sends back to the gamepads leaves through `take_outputs` (output reports of raw HID
gamepads) and `take_rumble` (the motors of the Xbox 360 ones, converted or wired Xbox).

Backends: `linux` (feature `linux-portal`: libei through the `RemoteDesktop` portal and uinput),
`windows` (feature `windows-sendinput`: `SendInput`; gamepads through the own driver of
`windows_vhid`, feature `windows-vhid`, or as keys with `GamepadToKeys`), `RecordingSink` for tests
and `NullSink` when there is none. `windows_vhid` is built wherever the feature is on: the driver
format is platform independent (and tested everywhere); only driver access is Windows-only.

### InputSink

Destination of input on the host. It is `Send` because it lives in the session's `inject` thread.

- `inject(event, guest)`: injects one event on behalf of `guest` (already authorised).
- `inject_batch(events, guest, errors) -> usize`: injects several events of `guest` at once, in
  order. Sinks that can write them together (one uinput or EI frame, one `SendInput` call): a packet
  with `LeftX` and `LeftY` reaches the game as one stick sample, not two halves. Returns how many
  were applied and leaves in `errors` why the others failed (one per event or one for the whole
  group). Default: one by one with `inject`, counting failures.
- `tick(now) -> Option<Instant>`: periodic work of the sink (key auto-repeat where the system does
  not do it, `KeyRepeat`); the session calls it on every round of its thread and again, at the
  latest, at the returned instant. Default: nothing.
- `release_all(guest)`: releases everything `guest` holds (keys, buttons and its gamepad, which
  returns to rest).
- `assign_gamepad(slot)` (from 1) creates the virtual gamepad of the slot; `release_gamepad(slot)`
  destroys it.
- `prepare()`: prepares keyboard and mouse (opens the portal, which may ask the user) before the
  first event. The session calls it when keyboard and mouse are granted to some guest.
- `replace_eis(eis)`: the capture changed source with the room open and its new portal session
  brings another EIS connection (Linux): keyboard and mouse move to it. Where there is no portal,
  nothing.
- `host_cursor(at)`: where the host cursor is now, in `0..=65535` of the transmitted frame (the
  capture's, like `MouseMoveAbsolute`), or `None` if unknown. The session passes it before each group
  of events: a sink that turns positions into relative motion (a shared window on Linux) starts from
  there when the guest was still, in case something moved the host pointer. Default: nothing.
- `describe()`: backend name for warnings (`libei + uinput`, `SendInput`…).
- `connect_raw(slot, device)`: replaces the gamepad of `slot` with one identical to the guest's
  physical one (`device`, already validated by the session): with its descriptor if HID, with its
  identity if XInput. Default: `Unsupported("this host does not recreate raw gamepads")` and the slot
  keeps its converted gamepad.
- `raw_report(slot, data)`: one raw HID input report for the gamepad of `slot` (default
  `NoSuchSlot`).
- `disconnect_raw(slot)`: removes the raw gamepad of `slot` and puts back the converted one if the
  slot is still assigned (default `Ok`).
- `take_outputs()`: output reports (rumble, lights) the host driver sent to raw gamepads since the
  last call, as slot and bytes.
- `take_rumble()`: changes of the rumble motors that games asked of the host's Xbox 360 gamepads
  (converted and wired Xbox raw; raw HID ones send theirs in `take_outputs`) since the last call, per
  slot and in order. A gamepad removed or replaced with motors running leaves a `Rumble::OFF`. The
  session calls it often with gamepads assigned (on Linux also to answer games uploading effects in
  time).

### EIS and pointer area

- `EisConnection { fd, area }`: EIS connection (libei) already opened by whoever holds the
  `RemoteDesktop` portal session (the screen capture, which opens it after its `ScreenCast` session).
  `fd` (Unix only) is the EI protocol socket; `area` says what is transmitted, to put the guest's
  absolute position in the right place.
- `PointerArea`: zone of the desktop the guest sees, in compositor logical coordinates.
  - `Unknown` (default): the absolute position goes to the first region of the device.
  - `Monitor { x, y, mapping_id }`: a monitor: the EI region with its `mapping_id` or, if the portal
    does not give one, the region starting at `(x, y)` (top-left corner). `mapping_id` is the stream
    identifier the EI region repeats.
  - `Window { width, height }`: a window: Wayland does not say where it is, so the absolute position
    becomes relative motion scaled to its logical size.
- `EisProvider`: whoever gives the EIS connection when needed (blocks until it has it).

### Platform sink

- `SinkOptions { gamepad_to_keys, eis }`: `gamepad_to_keys` (Windows) turns gamepads into keys with
  the fixed profile of `GamepadToKeys` instead of the virtual gamepad driver (for example when it is
  not installed); ignored on Linux, which has uinput. `eis` (Linux): the EIS connection of the portal
  session shared with the capture; without it the sink opens its own `RemoteDesktop` session
  (devices only) when needed.
- `platform_sink(options)`: the platform sink, lazy: it opens no portal and creates no device until
  needed. Without a backend: `NullSink` with the reason `no injection backend built for this
  platform`.
- `status()`: injection status of this machine for `coroom doctor` (no sessions opened, no
  permissions asked); without a backend, one line saying so.
- `remote_control_ready()`, `virtual_pads_ready()` (`ready.rs`): the readiness checks, `Err` with
  the reason for the log. Linux: the RemoteDesktop portal answers in 3 s with version 2 and offers
  keyboard and pointer (`linux::remote_control`); `/dev/uinput` opens for writing
  (`linux::virtual_pads`). Windows: remote control is always there (SendInput); the virtual pad
  driver opens (`windows_vhid::ready`). Without a backend: `Err`.

Shared host state and test sinks: [inject-2](inject-2.md).
