# coroom-input: Windows virtual gamepads (devices)

## inject::windows_vhid, errors

- `DriverOp::{Open, Info, Create, Report, Destroy, Output, Rumble}`: driver operation, for error
  messages (open the control device, query the version, create a gamepad, send a report or state,
  remove a gamepad, collect outputs, read Xbox 360 rumble).
- `driver_error(op, slot, win32, detail)`: English error of a failed operation, from the Win32 code
  Windows turns the driver's `NTSTATUS` into (`slot`: wire slot). Known codes: `ERROR_ACCESS_DENIED`
  (5: the control device is exclusive, another coroom host may hold it, or the INF's SDDL only allows
  SYSTEM, administrators and the logged-in user), `ERROR_FILE_NOT_FOUND`, `ERROR_PATH_NOT_FOUND`,
  `ERROR_DEVICE_NOT_CONNECTED`, `ERROR_DEVICE_REMOVED` (2, 3, 1167, 1617: the device is gone),
  `ERROR_BUSY` (170, `STATUS_DEVICE_BUSY`: another program activated that Xbox 360),
  `STATUS_INVALID_PARAMETER` (87: out of range), `STATUS_INVALID_BUFFER_SIZE` /
  `ERROR_INVALID_USER_BUFFER` (1784: driver and coroom versions differ), `STATUS_NOT_IMPLEMENTED` /
  `STATUS_INVALID_DEVICE_REQUEST` (1, 120: unknown command, versions differ) and `ERROR_NOT_SUPPORTED`
  (50, `STATUS_NOT_SUPPORTED`: VHF could not take that descriptor). Other codes keep only `detail`.
- `not_installed_error()`: the driver is not there (no coroom control device): `GamepadUnavailable`
  with `DRIVER_HELP`.

## inject::windows_vhid, devices and pacing

- `VhidDevice` (`Send + 'static`): what `VhidGamepads` needs from the driver (HID gamepads 0 to 7 and
  Xbox 360 ones 0 to 3). On Windows it is `DriverHandle`; tests use a fake. `create(pad, spec)` creates
  or replaces HID gamepad `pad`, `destroy(pad)` removes it, `input(pad, report)` sends an input
  report, `take_output()` the oldest waiting output, `xusb_slots()` the installed Xbox 360 ones,
  `xusb_activate(slot, vendor, product)` (games start seeing it), `xusb_deactivate(slot)`,
  `xusb_state(slot, state)`, `xusb_rumble(slot)` (the last rumble a game asked).
- `Target::{Xusb(0..=3), Hid(0..=7)}`: which driver device carries a slot.
- `Wire::{Hid(report), Xusb(state)}`: what is sent through a device: the generic report or an Xbox 360
  state. Buttons and d-pad (`digital`, `hat`) never wait for their turn.
- `ReportPacer`: when to send the reports of a converted gamepad: on every change, axes at most every
  `REPORT_INTERVAL` (what arrives earlier waits and is replaced by the newest), buttons and d-pad at
  once; without changes the last one again every `KEEPALIVE_INTERVAL`.
  - `offer(report, now)`: new state at `now`: returns the report if it must go now (call `sent` if it
    was sent); otherwise it stays pending. Going back to the value already sent forgets what was
    pending.
  - `sent(report, now)`: note that `report` left at `now`.
  - `deadline()`: when the pending report is due, if any. `take_due(now)`: the pending report if due.
  - `keepalive_deadline(keepalive)`: when to repeat the last report (nothing pending).
    `take_keepalive(now, keepalive)`: the last report if its repeat is due (call `sent` if sent). With
    something pending, the pending one (already newer) goes instead of the repeat.
- `Raw`: the raw gamepad of a slot: HID with its descriptor (converted events are ignored) or a wired
  Xbox with its identity (through the converted path).
- `Pad`: per slot: target, report state, pacer, owner, raw mode and the last Xbox 360 rumble read
  (`sequence`) and given to the guest. `paced()`: the pacing thread handles it (raw HID does not: it
  passes untouched).
- `State`: pads per wire slot (1 to 8), the device, the keepalive interval (`KEEPALIVE_INTERVAL`;
  tests lengthen it), whether the failure to collect driver outputs was already reported (once until
  it works again, not every 5 ms), the same for Xbox 360 rumble, and the motor stops of gamepads
  removed or replaced while vibrating (for the next `take_rumble`).
  - `send(device, target, wire)`: sends `wire` through the device of `target`; if the target changed
    in between, the next report sends it.
  - `push(slot, now)`: sends the state of `slot` when due (or leaves it pending).
  - `flush_due(now)`: sends what is pending and due and repeats states that went `keepalive` without
    leaving; returns when the next is due.
  - `take_pad(slot)`: removes the gamepad of `slot` (without closing its device); if it vibrated, the
    guest stops it.
  - `free_xusb()`: the first installed Xbox 360 no slot carries.
  - `open_target(slot, identity)`: prepares a device for `slot`: a free Xbox 360 with `identity` or,
    when none is left (and `identity` is the converted one), the generic gamepad.
  - `close_target(target)` and `reopen_converted(slot, owner)`: give `slot` (without a device) a new
    converted one at rest.
- `VhidGamepads`: virtual gamepads through the `coroomvhid` driver: the gamepad of each slot is created
  when assigned and removed when released.
  - `with_device(device)`: gamepads over `device`, with the `coroom-vhid` thread that sends pending
    axis reports and repeats the state every `KEEPALIVE_INTERVAL`.
  - `assign(slot)`: creates the converted gamepad of `slot` (1 to 8) at rest: an Xbox 360 if one is
    free, otherwise the generic one. If it exists, nothing. The first report leaves the gamepad in a
    known state (sticks centred, nothing pressed) and the thread starts repeating it.
  - `release(slot)`: removes the gamepad of `slot`.
  - `connect_raw(slot, device)`: replaces the gamepad of `slot` with one identical to the guest's: HID
    with its descriptor, or an Xbox 360 with its VID/PID for a wired Xbox. The converted one is
    released first: its Xbox 360 becomes free and, with the generic one, the HID takes the same
    number. If it cannot be done, the slot stays as it was (converted) and the reason is returned (a
    descriptor Windows rejects; no free Xbox 360 for a wired Xbox).
  - `raw_report(slot, data)`: a raw report for the HID gamepad of `slot`.
  - `disconnect_raw(slot)`: back to the converted gamepad in `slot` (if it was raw): the HID is
    removed and an Xbox 360 is taken again, at rest.
  - `take_outputs()`: output reports (rumble, lights) the system sent to raw gamepads since the last
    call, per slot and in coroom's protocol format. A bounded batch per call: the driver keeps at most
    64. Features and other gamepads' outputs are not returned.
  - `take_rumble()`: changes of the rumble games asked of the slots' Xbox 360 gamepads since the last
    call (and the stops of those removed while vibrating), per slot. The same value twice is not a
    change; the generic gamepad has nowhere to read it from.
  - `inject(event, guest)`: applies a gamepad event of `guest` (the session already checked the slot is
    theirs). `release_guest(guest)`: returns to rest the converted gamepads of `guest`.
  - `wake_if_pending(state)`: wakes the report thread when something is pending (with a deadline it
    may not know).
  - `assigned_slots()` and `targets()` (the device of each slot).
  - Dropping it closes the handles: the driver removes the HID gamepads and deactivates the Xbox 360
    ones.

## inject::windows_vhid::driver (Windows)

Access to the real driver. The `unsafe` is that of cfgmgr32, `CreateFileW`, `DeviceIoControl` and
`CloseHandle` (`docs/development/unsafe.md`).

- `win32_code(err)`: the Win32 code of a `windows` error (`HRESULT_FROM_WIN32`).
- `OwnedHandle`: a file handle closed when dropped.
- `open_path(path)`: opens a device by its interface path (NUL-terminated), synchronous.
- `control(handle, code, input, output)`: synchronous `DeviceIoControl`; returns the bytes written to
  `output`.
- `interfaces()`: paths (with their NUL) of the driver interfaces present. The list can grow between
  the two calls (`CR_BUFFER_SMALL`): it retries; the result is a `REG_MULTI_SZ` (paths separated by
  NUL and ending with two).
- `DriverHandle`: the control device and the driver's Xbox 360 devices, open. Opening takes the
  control device (exclusive) and every Xbox 360 present.
- `open()`: opens the driver for `VhidGamepads`. `status()`: driver status for `coroom doctor`.

## Tests

`inject/windows_vhid/tests*.rs` (every platform): a small HID descriptor parser (short items, HID 1.11
§6.2.2) checks that the generic descriptor is a gamepad with 16 buttons, 6 axes and a hat and that
`PadReport::to_bytes` follows it field by field (fixed vectors and varied states); the hat has eight
directions and opposites cancel; `GENERIC_DESCRIPTOR` is `report_descriptor.inc`; the constants,
IOCTLs, sizes, interface GUID, INF (both models, VHF below the control one, no kernel-mode driver of
its own, System class, SDDL for SYSTEM, administrators and the interactive user) and install scripts
(same values, test signing untouched) match the driver sources; request layouts; output
normalisation with a Bluetooth DualSense (input `0x31`, output `0x31` of 78 bytes and `0x39` of 547);
the pacer; and `VhidGamepads` over a fake device (bursts, Xbox 360 then generic slots, raw HID with
numbered reports, wired Xbox, rumble). `tests/windows_driver.rs` (Windows, ignored without the
driver, run by the driver test job after `install.ps1`) checks the installed driver: HID gamepads with
the requested VID/PID and descriptor (VHF from UMDF2), input reports, outputs and features both ways,
Xbox 360 gamepads visible in XInput only while used and with the sent state, rumble from
`XInputSetState` back to the client, and everything gone on close.
