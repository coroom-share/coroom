# coroom-input: Windows injection

## inject::windows (Windows, feature `windows-sendinput`)

Injection on Windows: keyboard and mouse through `SendInput`.

- **Keyboard** by scancode (`KEYEVENTF_SCANCODE`, with `KEYEVENTF_EXTENDEDKEY` for extended keys)
  with the evdev → set 1 table of `keymap`: the physical key, whatever the host layout. **Text**
  without a physical key (`InputEvent::Text`: the ñ or an emoji from the Android on-screen keyboard)
  goes with `KEYEVENTF_UNICODE` (`VK_PACKET`, the UTF-16 character in `wScan`): press and release,
  with both halves of a surrogate pair in a row outside the basic plane (press both, then release
  them, as `KEYEVENTF_UNICODE` requires). It does not touch held physical keys nor depend on the host
  layout.
- **Mouse**: relative with `MOUSEEVENTF_MOVE | MOUSEEVENTF_MOVE_NOCOALESCE` (so Windows does not merge
  motions); absolute with `MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK` over the captured area (the
  monitor or window WGC shares, wherever it is now; the source of `set_pointer_area_source` gives it)
  or, without it, over the primary monitor, expressed in virtual desktop coordinates, then
  `SetCursorPos` to the exact pixel: with two monitors the `SendInput` normalisation left the cursor
  off, more so near a corner. The injecting thread is per-monitor DPI aware v2, so the captured area,
  the virtual desktop and `SetCursorPos` are all in physical pixels. Wheel with
  `MOUSEEVENTF_WHEEL`/`HWHEEL` (`WHEEL_DELTA` = 120, like the wire).
- **Gamepads** (feature `windows-vhid`): through the own UMDF2 driver (`windows_vhid::VhidGamepads`),
  opened when the first slot is assigned: one Xbox 360 per slot (the generic one when none is left)
  and, raw (`InputSink::connect_raw`), the guest's HID gamepad with its VID/PID and descriptor or a
  wired Xbox with its identity. Without the driver, `assign_gamepad` returns
  `InputError::GamepadUnavailable` with the installation guide; the key mapping
  (`--gamepad-to-keys`, `GamepadToKeys`) remains available.

The events of a packet leave in **one** `SendInput` call (`inject_batch`): Windows queues them
together and in order, with no other thread in between.

**Key repeat**: `SendInput` writes a press and never repeats it, so holding Backspace from the guest
would delete one character. The capture does not send the guest's system repeat (it would be the
guest's rate and waste datagrams), so it is synthesised here with the **host's** delay and rate
(`SPI_GETKEYBOARDDELAY` and `SPI_GETKEYBOARDSPEED`, read from the system on every press, not fixed)
with `KeyRepeat`: the last pressed key repeats until released, as on a keyboard. The session calls
`InputSink::tick` when due.

The `unsafe` of this module is calling `SendInput`, `GetSystemMetrics`, `GetCursorPos`,
`SetCursorPos`, `SetThreadDpiAwarenessContext` and `SystemParametersInfoW`
(`docs/development/unsafe.md`).

### Items

- `GAMEPAD_HELP`: why there is no virtual gamepad on Windows without the driver (no user-mode API to
  create a gamepad; install the driver, `drivers/windows-vhid/README.md`, or use
  `coroom host --gamepad-to-keys`).
- `PointerArea { left, top, width, height }`: a screen rectangle in virtual desktop coordinates
  (physical pixels).
- `PointerAreaSource` and `set_pointer_area_source(source)`: who says which screen area is captured.
  The absolute mouse (relative to the frame) is taken to that area. It is queried on every motion, so
  it can follow a moving window. If it gives `None` (or there is no source), the primary monitor is
  used. `captured_area()` is the area per the source, if any and valid.
- `status()`: host input status for `coroom doctor`, including whether the virtual gamepad driver is
  installed and its version (or that the build lacks `windows-vhid`).
- `system_key_repeat()`: delay and rate of the system key repeat (Control Panel → Keyboard); Windows
  factory values if the system does not answer: 500 ms and about 30 per second (`(1, 31)`).
- `SendInputSink`: keyboard and mouse through `SendInput`, gamepads through the `coroomvhid` driver.
  It holds the repeat of the last pressed key, the reused `INPUT`s of a group, the keys and buttons of
  the group noted in `pressed` (to undo if it fails) and the driver, opened when the first slot is
  assigned (without the driver it retries on the next).
  - `new()`: ready sink (needs no permissions).
  - `kbm_batch(guest, events)`: a run of keyboard and mouse events of `guest` in one `SendInput` call;
    returns how many were applied. A key without a scancode does not reach the system and its note is
    undone; if nothing reached the system the notes are undone in reverse order. Each press reads the
    host rate again, in case it changed.
  - `kbm_segment(...)`: a keyboard and mouse group is cut after each absolute motion, which takes the
    cursor to its exact pixel (`place_cursor`) before what follows (a click).
  - `send(inputs)`: one `SendInput` call; delivering fewer events than given is an error (perhaps a
    window with more privileges has the focus).
  - `keyboard(code, pressed)`, `unicode(unit, pressed)` (one UTF-16 unit with `KEYEVENTF_UNICODE`,
    `wVk` zero), `mouse(...)`, `button(...)`, `absolute(x, y)` (normalised position of the captured
    area, or the primary monitor, in normalised virtual desktop coordinates `0..=65535`).
  - `inject_batch`: consecutive keyboard and mouse runs go in one `SendInput` call each; gamepad
    events go to the driver one by one (it has its own pace).
  - `tick(now)`: repeats the last pressed key when due and says when to come back. If the system does
    not accept it now (another window with more privileges) it stops insisting until the next press.
  - `release_gamepad`: without an open driver no gamepad was created.
  - `gamepad(event, guest)`: a gamepad event goes to the driver if it is open.
- `per_monitor_aware()`: makes the thread per-monitor DPI aware v2 (once per thread): `GetSystemMetrics`,
  monitor rectangles and `SetCursorPos` in physical pixels, like the WGC frame and
  `DWMWA_EXTENDED_FRAME_BOUNDS`. Without it, with scaling other than 100 % (or different per monitor)
  some things went in logical pixels and others in physical ones.
- `virtual_desktop()`: origin and size of the virtual desktop in physical pixels.
- `target_pixel(x, y)`: the virtual desktop pixel for normalised `(x, y)` of the captured area, or of
  the primary monitor when there is none (its origin is the desktop's, (0, 0)).
- `place_cursor(x, y)`: takes the system cursor to the exact pixel after the absolute `SendInput`
  (which games with raw input need to see). The first time `SendInput` left it elsewhere it logs it
  with the desktop measures.
