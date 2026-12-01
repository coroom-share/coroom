# driver: Xbox 360 devices

`Root\coroomxusb`: each device answers the xusb22 IOCTLs of `xinput1_4.dll` and
Windows.Gaming.Input with the state the client writes, and keeps the last vibration games set
(`IOCTL_XUSB_SET_STATE`) until the client reads it (`COROOM_VHID_IOCTL_XUSB_RUMBLE`). Microsoft does
not document those IOCTLs; the values follow HIDMaestro (MIT License, Copyright (c) hifihedgehog,
`driver/companion.c`), which checked them against a wired Xbox 360 controller.

## xusb22 IOCTLs (`driver.h`)

| Name | Code |
|---|---|
| `IOCTL_XUSB_GET_INFORMATION` | `0x80006000` |
| `IOCTL_XUSB_GET_CAPABILITIES` | `0x8000E004` |
| `IOCTL_XUSB_GET_LED_STATE` | `0x8000E008` |
| `IOCTL_XUSB_GET_STATE` | `0x8000E00C` |
| `IOCTL_XUSB_SET_STATE` | `0x8000A010` |
| `IOCTL_XUSB_WAIT_GUIDE` | `0x8000E014` |
| `IOCTL_XUSB_GET_BATTERY_INFO` | `0x8000E018` |
| `IOCTL_XUSB_POWER_INFO` | `0x80006380` |
| `IOCTL_XUSB_WAIT_FOR_INPUT` | `0x8000E3AC` |
| `IOCTL_XUSB_GET_INFORMATION_EX` | `0x8000E3FC` |

`COROOM_XUSB_VERSION` `0x0103`: XUSB protocol version of a wired Xbox 360 controller.
`COROOM_XUSB_STATE_SIZE` 29: the state of `GET_STATE` and `WAIT_FOR_INPUT`.

## setup and state (`xusb.c`)

- `CoroomAddXusb`: allocates and zeroes the context with its slot, creates the lock, a
  **parallel** default queue with `CoroomEvtXusbIoctl`, the manual `WaitQueue`, the watchdog
  (`COROOM_WATCHDOG_PERIOD_MS`) and pump (`COROOM_XUSB_PUMP_MS`) timers, and the
  `GUID_DEVINTERFACE_COROOM_XUSB` interface. The framework enables it at start;
  `CoroomEvtSelfManagedIoInit` turns it off until a client activates the slot.
- `CoroomXusbPutGamepad`: the `XINPUT_GAMEPAD` at offset `0x0B` of the 29-byte state: buttons
  (u16), left and right triggers, then the four thumb axes as u16 LE at `0x0F`, `0x11`, `0x13`,
  `0x15`.
- `CoroomXusbBuildState`: zeroed 29 bytes, version at 0, state byte 2 (`0x01`; `0x03` "resumed" for
  the `WAIT_FOR_INPUT` variant that Windows.Gaming.Input reads), packet number (u32) at 5 and the
  gamepad, read under the lock. The wait variant also sets byte 9 to `0x00` and the payload marker
  `0x14` at byte 10.
- `CoroomXusbPumpOnce`: completes one parked `WAIT_FOR_INPUT` with the current state (wait
  variant), if any.
- `CoroomEvtXusbPump`: one `CoroomXusbPumpOnce` per tick while the device has an owner.
- `CoroomEvtXusbWatchdog`: with an owner, not resting, and no state for
  `COROOM_VHID_WATCHDOG_MS`: zeroes the state, bumps the packet number and marks it resting (the
  client stopped: at rest, nothing pressed).
- `CoroomXusbDeactivate`: under the lock clears the owner and the state, zeroes both motors and
  bumps the rumble sequence; then, if `Started`, disables the XUSB interface and completes every
  parked `WAIT_FOR_INPUT` with `STATUS_DEVICE_NOT_CONNECTED`.

## client commands (`xusb_client.c`)

- `CoroomXusbActivate` (`XUSB_ACTIVATE`): needs a file object (`STATUS_ACCESS_DENIED`) and exactly
  a `COROOM_VHID_XUSB_ID`. `STATUS_DEVICE_BUSY` when another file owns it. Sets the owner, the
  identity (zero fields: `0x045E`/`0x028E`), zero state, bumps the packet number, resets the tick
  and `Resting`, zeroes the motors and bumps the rumble sequence; then, if `Started`, enables the
  XUSB interface. Reactivating by the owner is allowed.
- `CoroomXusbSetState` (`XUSB_STATE`): exactly a `COROOM_VHID_XUSB_STATE`; only the owner
  (`STATUS_ACCESS_DENIED`). When the state changed, or the device was resting, stores it and bumps
  the packet number; always refreshes the tick and clears `Resting`. A change pumps one
  `WAIT_FOR_INPUT` right away, so Windows.Gaming.Input gets it now instead of on the next tick.
- `IOCTL_XUSB_SET_STATE` input (`COROOM_XUSB_SET_STATE_SIZE` 5 bytes, from `XInputSetState`): the
  controller index on the device, the LED state, the left (strong) and right (weak) motor speeds as
  the high byte of `XINPUT_VIBRATION`, and what to change (`COROOM_XUSB_SET_LED` `0x01`,
  `COROOM_XUSB_SET_VIBRATION` `0x02`).
- `CoroomXusbGameSetState`: a game sets the vibration, kept for the client: each motor byte times
  257 and a new sequence. Requests without vibration (LEDs only, or shorter than 5 bytes) are
  accepted and ignored, as a wired controller without motors would.
- `CoroomXusbTakeRumble` (`XUSB_RUMBLE`): only the owner; copies the rumble out.

## dispatch (`xusb_ioctl.c`)

- `CoroomEvtXusbIoctl`: `GET_INFO` (kind XUSB, its slot, `Active` = has an owner) for anyone;
  `XUSB_ACTIVATE`, `XUSB_STATE`, `XUSB_RUMBLE`; `XUSB_DEACTIVATE` only by the owner
  (`STATUS_ACCESS_DENIED` otherwise). Any other code needs an owner
  (`STATUS_DEVICE_NOT_CONNECTED` otherwise): `WAIT_FOR_INPUT` is parked in `WaitQueue` until the
  next state or pump tick; the rest go to `CoroomXusbStandard`, which completes the request itself.
- `CoroomXusbStandard`: answers into a zeroed 64-byte buffer, VID/PID read under the lock:
  - `GET_INFORMATION`: version, `0x01` at 2 (one controller on this device), VID at 8, PID at 10;
    12 bytes.
  - `GET_INFORMATION_EX`: the same plus `0x01` at 3; as many bytes as the caller's buffer, up to 64.
  - `GET_CAPABILITIES`: the two forms a wired controller answers: 24 bytes, or 36 when the caller's
    buffer has room (a 16-byte header `03 01 01 01 0C 00`, VID, PID, `10 01`, the slot,
    `FA 34 22`, then the same capabilities): all buttons, full-range triggers and sticks, both
    vibration motors.
  - `GET_STATE`: the 29-byte state (not the wait variant).
  - `GET_LED_STATE`: 3 bytes, byte 2 = `0x06 + slot` (player LED of its slot; 6 is player 1 on).
  - `GET_BATTERY_INFO`: 4 bytes, `0x01` (wired) and `0x03` (full) at 2 and 3.
  - `SET_STATE`: `CoroomXusbGameSetState`, no output.
  - `POWER_INFO`: accepted and ignored.
  - `WAIT_GUIDE`: `STATUS_INVALID_DEVICE_REQUEST`, no guide notification: `xinput1_4.dll` falls
    back to polling.
  - anything else: `STATUS_INVALID_DEVICE_REQUEST`.
