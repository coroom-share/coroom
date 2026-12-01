# coroom-input: Linux injection (libei)

## inject::linux

Injection on Linux (feature `linux-portal`): keyboard and mouse through **libei** and gamepads through
**uinput** ([uinput](uinput.md)); raw HID gamepads through UHID ([uhid](uhid.md)) or virtual USB
([usbip](usbip.md)).

### libei

`reis` 0.7 (maintained): the host is an EI *sender*. The socket comes from the `RemoteDesktop` portal
(`ConnectToEIS`, portal version 2, xdg-desktop-portal ≥ 1.17):

- with PipeWire capture, from the `RemoteDesktop` session the capture opens right after its
  `ScreenCast` one (see `coroom_capture::pipewire`), which arrives as an `EisProvider` together with
  the transmitted area;
- otherwise (synthetic source), by opening here a devices-only `RemoteDesktop` session.

The connection opens in its own thread the first time it is needed (`InputSink::prepare` or the
first event): until the user accepts the dialog, events are refused with `InputError::NotReady`. That
thread performs the handshake, binds to the seat capabilities `pointer`, `pointer_absolute`,
`keyboard`, `scroll` and `button`, and serves the devices (`resumed` → `start_emulating`). The events
of a packet leave together (`inject_batch`): one request per event, one `frame` per touched device and
a single `flush`, like a real keyboard or mouse grouping in one frame what happens at once.

The absolute position is scaled to the region of the absolute device that matches the captured
monitor (`PointerArea::Monitor`: the one with its `mapping_id`, or the one starting at its position;
without data, the first, with a log warning when there are several). With a window Wayland does not
say where it is: the absolute position becomes relative motion scaled to its size
(`PointerArea::Window`). The wheel goes through `scroll_discrete` (1/120 of a notch, positive is
down in EI, up on the wire).

**Text without a physical key** (`InputEvent::Text`): the EI keyboard announces its XKB keymap
(`ei_keyboard.keymap`), read when the device arrives (`xkb::TextKeymap`; a new keymap comes with a new
device), and the active layout arrives in `ei_keyboard.modifiers`, with locked and latched modifiers.
Each character is typed with the key and modifiers that give it in that layout with that state and
with what guests hold (which is never released), or with a dead key and another per the host's
compose table (the á of the Spanish layout): the missing modifiers and the key are pressed in one
frame and released in the next. What cannot be typed that way is dropped (with a `debug` log line).

### Items

- `UINPUT_HELP`: what to do if `/dev/uinput` is not accessible (install coroom's udev rule
  `KERNEL=="uinput", SUBSYSTEM=="misc", TAG+="uaccess", OPTIONS+="static_node=uinput"`, reload udev
  and log in again; Flatpak also needs `--device=all`).
- `EI_DEVICE_WAIT` (5 s): maximum wait for EI devices after accepting the portal.
- `monotonic_us()`: microseconds of `CLOCK_MONOTONIC`, the clock of EI `frame`s.
- `all_or_nothing(events, target, queue)`: writes all `events` or none: `target` resolves the
  destination of each (`None`: not through here) before `queue` writes the first, so a missing
  destination does not leave the earlier ones half written. Returns the touched destinations, without
  repeats, in touch order.
- `EiDevice`: an EI device of the compositor: whether it is active (`resumed`), the text keymap of
  its keyboard and the keyboard state (`ei_keyboard.modifiers`). Devices compare by identity so their
  `frame` is not repeated. `EiState` holds the devices the `ei` thread serves.
- `EiInput`: the negotiated EI connection (used by the `inject` thread; the `ei` thread serves it),
  with the transmitted area, the window pointer (`PointerArea::Window`), the real host cursor
  (`InputSink::host_cursor`), where the last absolute position took the pointer (compositor pixels,
  to pair each absolute position with its relative motion) and its own portal session if not shared
  with the capture (closed when dropped).
  - `connect(fd, ...)`: handshake with `fd` and start of the `ei` thread; returns once some device is
    ready or `EI_DEVICE_WAIT` passes.
  - `inject_many(events, strokes)`: writes the (already `PressedKeys`-filtered) keyboard and mouse events at
    once: one request per event, one `frame` per device and a single `flush`. All or nothing: the
    device of each event is resolved before queueing the first, so a device that is not ready returns
    the error without leaving anything half done (the caller undoes its notes for the whole group,
    and an already written key would stay pressed). Each `Text` is typed with its `strokes`, in order.
    The relative frame goes before the absolute one: without a lock, the absolute must be last and
    leave the pointer exactly where the guest's is.
  - `target(event)`: the EI device `event` goes to (`None` if not through EI: gamepads), writing
    nothing; it fails when the compositor offers no active device with the needed capability.
  - `text_typing(ch, held)`: how to type `ch` with the keymap of the EI keyboard it will go to, against
    its state and what guests hold, without releasing any of that. `None` (with a log line) when it
    cannot: no keyboard, no keymap or no way to produce the character.
  - `type_text(device, typing)`: per stroke, its modifiers and the key in one frame and the key and
    modifiers released in reverse order in the next (the caller closes the last), like pressing and
    releasing on a keyboard; with a dead key, the dead key then the other.
  - `queue(device, event)`: puts `event` in the queue of the device `target` gave (no `frame`).
    `motion` and `absolute` queue a relative or absolute pointer motion; `device(state, capability)`
    is the first active device with that capability.
  - `with_relative(event)`: each absolute position on the shared monitor paired with the relative
    motion that leads to it from the previous one, like a real mouse (which gives both). `None` when
    not needed (a window: it already goes relative) or the compositor lacks one of the two devices.
    Needed because an EI absolute motion carries no delta: KWin passes it with zero delta
    (`processMotionAbsolute`) and, with the pointer locked by a game (Proton and Xwayland lock it to
    capture and centre the mouse), it does not move it. Without a lock the relative motion moves the
    pointer and the absolute one leaves it exactly on the guest's.
- `EiInput::absolute_point(device, x, y)`: the compositor point (in the captured monitor region of
  the absolute device) for `x, y` in `0..=65535` of the frame.
- `monitor_region(regions, area)`: EI region of the shared monitor: the one with its `mapping_id`
  (what portal and compositor agree to match stream and region), else the one starting where the
  portal says the monitor is and, without either, the first. The `bool` says whether the exact one
  was found. Matching by position is only safe when the portal gave no identifier: with one no region
  knows, the position may be the (0, 0) set when the portal gives none. With several monitors the
  first region may not be the shared one (the pointer would land on another screen), so it warns
  once.
- `relative_step(last, point)`: relative motion in whole pixels from `last` to `point`; `last` moves
  to where that motion arrives, so rounding never accumulates. `None` without a reference or without
  motion.
- `WINDOW_RESYNC` (150 ms): how long the guest must be still for the next motion to start from the real host
  cursor instead of the own count (`WindowPointer::motion`).
- `WindowPointer`: the pointer inside a shared window. Wayland does not say where the window is, so the
  guest's absolute position becomes relative motion: the difference between where it wants to go and
  where the pointer is. Where it is: the own count (where it last moved) while the guest moves, and
  the real host cursor (the capture's) after `WINDOW_RESYNC` still. Without the latter, if something
  moves the host pointer (a game centring it on capture), the own count drifts forever and every
  click lands out of sight. The capture cursor arrives up to one frame late, so it is never used in
  the middle of a motion (it would add again what already moved). `motion(target, size, host)`: the
  motion that takes the pointer to `target` (`0..=65535` of a window of `size` pixels) knowing the
  host cursor is at `host`; `None` if there is no need or it is not known yet from where (without
  own count or cursor, this position becomes the reference).
- `ei_loop`: the `ei` thread: handshake, seats and devices.
- `PortalGuard`: own `RemoteDesktop` portal session, opened in the `input-portal` thread and closed
  when dropped; `own_portal()` opens a keyboard-and-pointer-only session and returns the EI socket. A refused
  dialog is `PermissionDenied`; a missing portal, a version below 2 (libei needs xdg-desktop-portal
  1.17 or later) or a D-Bus failure are explained in the error (`portal_error`).
- `EiBackend`: the lazy connection: `start()` launches the `ei-connection` thread with the provider
  (or the own portal) and `ready()` gives the `EiInput` or `NotReady` while the user has not accepted.
- `status()`: host input status for `coroom doctor`: the `RemoteDesktop` portal version and access
  to `/dev/uinput` and `/dev/uhid`, without opening a session or asking permission. Raw gamepads go
  through UHID with their own udev rule: without it every guest gamepad arrives converted, and the
  diagnosis says so.
