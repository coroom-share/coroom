# driver: protocol (`coroom_vhid.h`)

Public interface of `coroomvhid.dll`, shared by the driver and its user-mode clients and shipped in
every package. Include it after `<windows.h>` (or the WDF headers), which define the fixed-size
integer types, `GUID` and `CTL_CODE`. `C_ASSERT` comes from the WDK and the Windows SDK
(`winnt.h`).

The Rust client (`crates/input/src/inject/windows_vhid.rs`) does not compile this header: it
mirrors every value and its tests (`windows_vhid/tests/header.rs`) parse the file to check that
both sides agree. Keep every `#define NAME VALUE` line simple: one decimal or hexadecimal literal,
or an `L"..."` string. Bump `COROOM_VHID_PROTOCOL_VERSION` on any change.

## constants

| Name | Value | Meaning |
|---|---|---|
| `COROOM_VHID_PROTOCOL_VERSION` | 4 | returned by `GET_INFO`; 4 added `IOCTL_XUSB_RUMBLE` |
| `COROOM_VHID_MAX_PADS` | 8 | HID gamepads of the control device, pads `0..MAX_PADS-1` |
| `COROOM_VHID_XUSB_SLOTS` | 4 | Xbox 360 devices, slots `0..3` (XInput has four user indexes) |
| `COROOM_VHID_HARDWARE_ID` | `Root\coroomvhid` | control device (INF, `install.ps1`) |
| `COROOM_VHID_XUSB_HARDWARE_ID` | `Root\coroomxusb` | Xbox 360 devices |
| `COROOM_VHID_SLOT_VALUE` | `CoroomSlot` | DWORD in the hardware key (`Device Parameters`) of every Xbox 360 device with its slot; `install.ps1` writes it, the device refuses to start without it |
| `COROOM_VHID_INTERFACE_GUID` | `{7C6B2C3E-55D1-4C7A-9C4B-2E0B6F1D8A41}` | private interface of both kinds |
| `COROOM_VHID_MAX_DESCRIPTOR` | 4096 | report descriptor bytes |
| `COROOM_VHID_MAX_REPORT` | 512 | report bytes |
| `COROOM_VHID_MAX_FEATURES` | 32 | feature reports per gamepad |
| `COROOM_VHID_MAX_FEATURE_BYTES` | 8192 | feature report bytes per gamepad |
| `COROOM_VHID_WATCHDOG_MS` | 1000 | rest timeout, see below |
| `COROOM_VHID_MAX_OUTPUTS` | 64 | outputs kept for the client until it reads them |
| `COROOM_VHID_XBOX360_VENDOR_ID` / `_PRODUCT_ID` | `0x045E` / `0x028E` | identity of converted gamepads (wired Microsoft Xbox 360 controller) |

The gamepad limits are those of the coroom wire protocol (`coroom-proto` `hid` and `input`).

**Watchdog**: a gamepad created with a rest report (`NeutralLength > 0`) goes back to it when no
input report arrives for `COROOM_VHID_WATCHDOG_MS`, and an active Xbox 360 device goes to rest
too, so a client that hangs does not leave a button held down. A live client repeats its last
report well within it.

## IOCTLs

`CTL_CODE(FILE_DEVICE_UNKNOWN, function, METHOD_BUFFERED, FILE_READ_DATA | FILE_WRITE_DATA)`,
functions `0x900` and up (`COROOM_VHID_CTL` and `C_ASSERT` check each value). Structures are
little endian, packed (`#pragma pack(1)`), without padding.

| IOCTL | Code | Device | Buffers |
|---|---|---|---|
| `GET_INFO` | `0x0022E400` | both | out: `COROOM_VHID_INFO` |
| `CREATE` | `0x0022E404` | control | in: `COROOM_VHID_CREATE` + data |
| `DESTROY` | `0x0022E408` | control | in: `UINT8` pad |
| `INPUT` | `0x0022E40C` | control | in: `COROOM_VHID_INPUT` + report |
| `TAKE_OUTPUT` | `0x0022E410` | control | out: `COROOM_VHID_OUTPUT` + data |
| `XUSB_ACTIVATE` | `0x0022E440` | Xbox 360 | in: `COROOM_VHID_XUSB_ID` |
| `XUSB_DEACTIVATE` | `0x0022E444` | Xbox 360 | none |
| `XUSB_STATE` | `0x0022E448` | Xbox 360 | in: `COROOM_VHID_XUSB_STATE` |
| `XUSB_RUMBLE` | `0x0022E44C` | Xbox 360 | out: `COROOM_VHID_XUSB_RUMBLE` |

The Xbox 360 devices also answer the xusb22 IOCTLs that `xinput1_4.dll` and
Windows.Gaming.Input send ([xusb](xusb.md)).

`COROOM_VHID_INFO.Kind`: `KIND_CONTROL` 0, `KIND_XUSB` 1. `COROOM_VHID_OUTPUT.Type`:
`OUTPUT_REPORT` 1, `OUTPUT_FEATURE` 2.

## structures

Sizes (`*_SIZE`, checked with `C_ASSERT` and by the Rust tests): `INFO` 8, `CREATE` 16, `INPUT` 4,
`OUTPUT_HEADER` 8, `XUSB_ID` 4, `XUSB_STATE` 12, `XUSB_RUMBLE` 8.

- `COROOM_VHID_INFO`: `UINT32 ProtocolVersion`; `UINT8 Kind`; `UINT8 Slot` (Xbox 360: its slot;
  control: `MAX_PADS`); `UINT8 Active` (Xbox 360: activated by a client; control: gamepads
  alive); `UINT8 Reserved` (zero).
- `COROOM_VHID_CREATE`: `UINT8 Pad` (`0..MAX_PADS-1`), `UINT8 Reserved`, `UINT16 VendorId`,
  `ProductId`, `VersionNumber`, `DescriptorLength` (`1..MAX_DESCRIPTOR`), `NeutralLength`
  (`0..MAX_REPORT`), `FeaturesLength` (`0..MAX_FEATURE_BYTES + 2 * MAX_FEATURES`), `Reserved2`.
  Followed by `DescriptorLength` bytes of report descriptor, `NeutralLength` bytes of rest input
  report (0: no watchdog) and `FeaturesLength` bytes of feature reports, each one a `UINT16`
  length followed by the report (its first byte is the report ID), which the driver answers when
  Windows reads them (`IOCTL_HID_GET_FEATURE`). Creating a pad that exists replaces it.
- `COROOM_VHID_INPUT`: `UINT8 Pad`, `UINT8 Reserved`, `UINT16 Length` (`1..MAX_REPORT`), then
  `Length` bytes of input report exactly as the descriptor declares it (its first byte is the
  report ID when the descriptor numbers them).
- `COROOM_VHID_OUTPUT`: `UINT8 Pad`, `UINT8 Type`, `UINT8 ReportId` (`HID_XFER_PACKET.reportId`),
  `UINT8 Reserved`, `UINT16 Length` (`0..MAX_REPORT`), `UINT16 Reserved2`, then `Length` bytes as
  Windows passed them (the client adds the report ID when it is missing). `TAKE_OUTPUT` returns
  the oldest output without waiting, or zero bytes when there is none; its output buffer must hold
  `OUTPUT_HEADER_SIZE + MAX_REPORT` bytes.
- `COROOM_VHID_XUSB_ID`: `UINT16 VendorId`, `UINT16 ProductId`: the identity the Xbox 360 device
  reports to XInput (zero: the Xbox 360 default).
- `COROOM_VHID_XUSB_STATE`: an `XINPUT_GAMEPAD`: `UINT16 Buttons` (`XINPUT_GAMEPAD_*` bits),
  `UINT8 LeftTrigger`, `RightTrigger`, `INT16 ThumbLX`, `ThumbLY`, `ThumbRX`, `ThumbRY` (Y up is
  positive).
- `COROOM_VHID_XUSB_RUMBLE` (only for the client that activated the device): the vibration games
  last asked with `XInputSetState` (`IOCTL_XUSB_SET_STATE`), without waiting. `UINT16 LeftMotor`
  (low-frequency, strong, `XINPUT_VIBRATION.wLeftMotorSpeed`), `UINT16 RightMotor`
  (high-frequency, weak), speeds `0..65535` (the XInput byte times 257); both zero after
  activation and deactivation. `UINT32 Sequence` grows with every vibration request and every
  reset, so the client can tell a new request from one it already read.

## generic gamepad descriptor

`report_descriptor.inc`: the HID report descriptor the client creates (through `CREATE`) for a
converted gamepad when every Xbox 360 slot is taken. Single source of truth: the Rust client sends
these bytes, and its tests parse the file to check its copy and report layout. Only hexadecimal
bytes (`0xNN`) and commas are allowed, one item per line.

Input report 1, 16 bytes including the report ID: byte 0 report ID (1); bytes 1-2 16 buttons, one
bit each (button 1 = bit 0 of byte 1); bytes 3-10 X, Y, Rx, Ry sticks, int16 LE, -32767..32767 (Y
down positive); bytes 11-14 Z, Rz left and right triggers, int16 LE, 0..32767; byte 15 hat switch
in bits 0-3 (0 = up, clockwise in 45 degree steps, 8 = centred) and 4 bits of padding. No output
or feature reports (no rumble).

Items in order: Usage Page (Generic Desktop), Usage (Game Pad), Collection (Application), Report
ID (1), Usage Page (Button), Usage Minimum (1), Usage Maximum (16), Logical 0..1, Report Size 1,
Count 16, Input (Data, Var, Abs); Usage Page (Generic Desktop), Usage X, Y, Rx, Ry, Logical
-32767..32767, Size 16, Count 4, Input; Usage Z, Rz, Logical 0..32767, Count 2, Input; Usage (Hat
Switch), Logical 0..7, Physical 0..315, Unit (English Rotation: degrees), Size 4, Count 1, Input
(Data, Var, Abs, Null State); Unit (None), Physical Maximum 0, Input (Constant): 4 bits of
padding; End Collection.
