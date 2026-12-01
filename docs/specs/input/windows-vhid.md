# coroom-input: Windows virtual gamepads (format)

## inject::windows_vhid (feature `windows-vhid`)

Virtual gamepads on Windows: client of the `coroomvhid.dll` driver (`drivers/windows-vhid/`, UMDF2,
protocol 4, specified in [driver](../driver.md)).

Windows has no user-mode API to create a gamepad. The driver has two device classes, both created
once by `install.ps1`:

- **Control** (`Root\coroomvhid`): a Virtual HID Framework source. Through it HID gamepads are created
  on the fly with any VID/PID, version and descriptor: the guest's gamepad **as is**
  (`VhidGamepads::connect_raw`) or the generic one of `report_descriptor.inc` (`PadReport`). Output
  reports the system sends (rumble, lights) wait in the driver until `VhidGamepads::take_outputs`
  collects them.
- **Xbox 360** (`XUSB_SLOTS`, `Root\coroomxusb`): XInput gamepads. They take the **converted**
  gamepads (`XusbState`) while free ones remain (every game sees them, also XInput-only ones) and
  wired Xbox gamepads as is, with their VID/PID. The rumble games ask of them (`XInputSetState`) is
  kept by the driver and `VhidGamepads::take_rumble` reads it (`XusbRumble`).

- **Format** (platform independent and tested on Linux): the structures and IOCTLs of
  `coroom_vhid.h` (`create_request`, `input_request`, `parse_output`, `XusbState::to_bytes`) and the
  reports of the generic gamepad. Tests read the header, the descriptor, the INF and the driver
  scripts and check this module says the same.
- **Slots**: wire slots go from 1 to 8; the driver's HID gamepads from 0 to 7 (slot minus one), and
  the Xbox 360 ones from 0 to 3 (the first free).
- **Pace** (converted gamepads): one report per change, capped at 500 Hz (`REPORT_INTERVAL`) for
  axes; buttons and d-pad always leave at once. A thread (`coroom-vhid`) sends what waited for its
  turn and repeats the state every `KEEPALIVE_INTERVAL`: if the driver goes `WATCHDOG` without news it
  leaves the gamepad at rest. Raw reports pass untouched (the guest repeats the last every 100 ms).
- `VhidGamepads` works over any `VhidDevice`; on Windows `DriverHandle` finds the devices by their
  interface (`CM_Get_Device_Interface_List`), checks the version (`COROOM_VHID_IOCTL_GET_INFO`) and
  talks to them with `DeviceIoControl`. The control device is exclusive: closing its handle (or
  coroom dying) makes the driver remove its gamepads.

### Constants (mirroring `coroom_vhid.h`)

- `PROTOCOL_VERSION` (4, `COROOM_VHID_PROTOCOL_VERSION`), `DRIVER_PADS` (8, `COROOM_VHID_MAX_PADS`, one
  per slot), `XUSB_SLOTS` (4, `COROOM_VHID_XUSB_SLOTS`; XInput has four).
- `HARDWARE_ID` (`Root\coroomvhid`), `XUSB_HARDWARE_ID` (`Root\coroomxusb`), `INTERFACE_GUID` (the
  private interface of both, `COROOM_VHID_INTERFACE_GUID`).
- `MAX_REPORT` (512), `MAX_FEATURES` (32), `MAX_FEATURE_BYTES` (8 KiB): limits of a gamepad
  (`COROOM_VHID_MAX_*`), the same as coroom's protocol.
- `ioctl`: `GET_INFO` (version, class and slot), `CREATE` (create or replace a HID gamepad), `DESTROY`,
  `INPUT` (input report of a HID gamepad), `TAKE_OUTPUT` (the oldest waiting output),
  `XUSB_ACTIVATE` (activate an Xbox 360 with a VID/PID), `XUSB_DEACTIVATE` (games stop seeing it),
  `XUSB_STATE` (`XINPUT_GAMEPAD`), `XUSB_RUMBLE` (the last rumble a game asked). Each is
  `CTL_CODE(FILE_DEVICE_UNKNOWN, function, METHOD_BUFFERED, FILE_READ_DATA | FILE_WRITE_DATA)`.
- `KIND_CONTROL` (0) and `KIND_XUSB` (1): `COROOM_VHID_INFO.Kind`. `OUTPUT_REPORT` (1) and
  `OUTPUT_FEATURE` (2): `COROOM_VHID_OUTPUT.Type`.
- `size`: bytes of the structures (`COROOM_VHID_*_SIZE`): `INFO`, `CREATE`, `INPUT`, `OUTPUT_HEADER`,
  `XUSB_ID`, `XUSB_STATE`, `XUSB_RUMBLE`.
- `XBOX360_VENDOR`/`XBOX360_PRODUCT` (`045E:028E`, `COROOM_VHID_XBOX360_*`): the Xbox 360 of converted
  gamepads (the wired one).
- Generic gamepad: `REPORT_ID` (1), `REPORT_LEN` (16, with the id), `AXIS_MAX` (32767, sticks and
  triggers), `HAT_NULL` (8, hat at rest), `GENERIC_DESCRIPTOR` (`report_descriptor.inc`; tests check
  they match). `offset`: `BUTTONS` (16 buttons, one bit each, HID button `n` = bit `n - 1`, `u16`
  little endian), `X`, `Y` (positive down, as in HID), `RX`, `RY` (positive down), `Z` (left
  trigger), `RZ` (right trigger), all `i16` little endian, and `HAT` (bits 0 to 3, then padding).
- `REPORT_INTERVAL` (2 ms, 500 Hz), `WATCHDOG` (1 s, `COROOM_VHID_WATCHDOG_MS`),
  `KEEPALIVE_INTERVAL` (250 ms, well below `WATCHDOG`).
- `DRIVER_HELP`: install the virtual gamepad driver (guide in `drivers/windows-vhid/README.md`);
  meanwhile `coroom host --gamepad-to-keys` turns gamepads into keys.

### Reports

- `driver_pad(slot)`: the driver's HID gamepad (0 to 7) of a wire slot (1 to 8); `NoSuchSlot` outside.
- `button_bit(button)`: bit of the button in the generic report (HID button `bit + 1`); the d-pad goes
  to the hat (`None`).
- `xinput_bit(button)`: bit of `XINPUT_GAMEPAD.wButtons` (`XINPUT_GAMEPAD_*`; Guide is the `0x0400`
  that `XInputGetStateEx` and Windows.Gaming.Input read).
- `PadReport`: state of a gamepad with wire values (sticks positive right and up, triggers in
  `0..=i16::MAX`), plus the d-pad (up, down, left, right). `neutral()`: at rest. `apply(event)`:
  applies a gamepad event (others are ignored). `set_button`, `set_axis` (wire value). `hat()`: 0 up
  and clockwise in 45° steps, `HAT_NULL` at rest; opposite directions cancel. `to_bytes()`: the
  generic input report (HID Y is positive down, the wire's up, so it is negated and clamped).
  `to_xusb()`: the Xbox 360 state.
- `XusbState { buttons, left_trigger, right_trigger, thumb_lx, thumb_ly, thumb_rx, thumb_ry }`
  (`COROOM_VHID_XUSB_STATE`, `XINPUT_GAMEPAD`): the d-pad is buttons, triggers 0 to 255, sticks as on
  the wire (positive up, like XInput). `to_bytes()`: the 12 bytes, little endian.
- `PadSpec { vendor, product, version, descriptor, neutral, features }`: a HID gamepad requested from
  the driver: `neutral` is the rest report (empty: no watchdog), `features` the feature reports the
  driver answers (each starting with its id). `generic()`: the generic gamepad.
- `create_request(pad, spec)`: data of `COROOM_VHID_IOCTL_CREATE` (fails when something does not fit
  the driver: `virtual gamepad: {what} does not fit in the driver`). `input_request(pad, report)`:
  data of `COROOM_VHID_IOCTL_INPUT`.
- `DriverOutput { pad, kind, report_id, data }`: one driver output (`COROOM_VHID_OUTPUT` and its data):
  HID gamepad 0 to 7, `OUTPUT_REPORT` or `OUTPUT_FEATURE`, `HID_XFER_PACKET.reportId`, and the bytes
  as Windows passed them. `parse_output(bytes)`: reads the answer of `TAKE_OUTPUT` (empty: nothing
  waiting).
- `normalize_output(summary, report_id, data)`: an output report in coroom's protocol format (that of
  `hidraw` and `hidapi` when writing): id first, 0 if the descriptor does not number them, with the
  size the descriptor declares for that report (`HidSummary::fit_output`). Windows passes it with or
  without the id depending on the case, and with `WriteFile` padded to the largest output report of
  the collection (`OutputReportByteLength`): the DualSense over Bluetooth declares one of 547 bytes, so
  its rumble (`0x31`, 78) arrived with 547 and did not fit the protocol. The exact report size tells
  whether the id is there; if it matches neither, the first byte decides.
- `XusbRumble { left, right, sequence }`: what `XUSB_RUMBLE` answers, the last rumble a game asked of
  an Xbox 360 (`XInputSetState`): left (big, `wLeftMotorSpeed`) and right (small,
  `wRightMotorSpeed`) motors 0 to 65535, and a sequence that grows with each request (and on
  activation or deactivation). `parse(bytes)` (little endian, no padding); `rumble()` the motors.
- `DriverInfo { protocol, kind, slot, active }`: what `GET_INFO` answers (protocol version,
  `KIND_CONTROL` or `KIND_XUSB`, Xbox 360 slot 0 to 3, whether it is in use). `parse(bytes)`;
  `check()`: whether this client can talk to that driver. An older driver (without Xbox 360 rumble) is
  refused explaining what to install; a wrong kind or slot asks to reinstall.

Errors and the device model: [windows-vhid-2](windows-vhid-2.md).
