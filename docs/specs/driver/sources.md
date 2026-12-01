# driver: sources

All files include `driver.h`, which includes the system headers and `coroom_vhid.h`, and every
`.c` file is a `ClCompile` item of `coroomvhid.vcxproj`.

## files

| File | Functions |
|---|---|
| `coroomvhid.c` | `DriverEntry`, `CoroomReadInitValue` (static), `CoroomEvtDeviceAdd`, `CoroomEvtDeviceCleanup`, `CoroomEvtDeviceD0Entry`, `CoroomEvtDeviceD0Exit`, `CoroomEvtSelfManagedIoInit`, `CoroomEvtSelfManagedIoCleanup`, `CoroomEvtFileCleanup` |
| `bytes.c` | `CoroomCompleteWithBytes`, `CoroomReadU16`, `CoroomWriteU16`, `CoroomWriteU32` |
| `control.c` | `CoroomAddControl`, `CoroomDestroyPad`, `CoroomDestroyAllPads`, `CoroomFeaturesAreValid`, `CoroomDescriptorHasReportIds` |
| `pad.c` | `CoroomContainerBase` (static), `CoroomCreatePad`, `CoroomDestroyRequest` |
| `control_ioctl.c` | `CoroomSubmitLocked`, `CoroomInput`, `CoroomTakeOutput` (the three static), `CoroomEvtControlIoctl`, `CoroomEvtControlWatchdog` |
| `vhf.c` | `CoroomPushOutput` (static), `CoroomEvtVhfWriteReport`, `CoroomEvtVhfSetFeature`, `CoroomEvtVhfGetFeature`, `CoroomEvtVhfGetInputReport` |
| `xusb.c` | `CoroomAddXusb`, `CoroomXusbPutGamepad` (static), `CoroomXusbBuildState`, `CoroomXusbPumpOnce`, `CoroomEvtXusbPump`, `CoroomEvtXusbWatchdog`, `CoroomXusbDeactivate` |
| `xusb_client.c` | `CoroomXusbActivate`, `CoroomXusbSetState`, `CoroomXusbGameSetState`, `CoroomXusbTakeRumble`, `COROOM_XUSB_SET_*` |
| `xusb_ioctl.c` | `CoroomXusbStandard` (static), `CoroomEvtXusbIoctl` |

Functions called from another file are declared in `driver.h`; the rest stay `static`.

## `driver.h`

- System headers: `WIN32_NO_STATUS` around `<windows.h>` so the `NTSTATUS` values come from
  `ntstatus.h`, not from the reduced set in `winnt.h`; `winioctl.h` (`CTL_CODE`); `initguid.h`
  so `DEFINE_GUID` defines the GUIDs in the DLL; `stdlib.h` (`malloc`, `free`); `string.h`
  (`memcpy`, `memset` and `memcmp` behind `RtlCopyMemory` and friends); `wdf.h`; `hidclass.h`
  (`HID_XFER_PACKET`); `vhf.h` (Virtual HID Framework, `VhfUm.lib` in user mode).
- `DEFINE_GUID` with `initguid.h` emits `__declspec(selectany)` definitions, so every translation
  unit that includes `driver.h` may define the GUIDs and the linker keeps one.
- `GUID_DEVINTERFACE_COROOM_VHID`: `COROOM_VHID_INTERFACE_GUID` (a Rust test parses this
  `DEFINE_GUID` line). `GUID_DEVINTERFACE_COROOM_XUSB` `{EC87F1E3-C13B-4100-B5F7-8B84D54260CB}`:
  the xusb22.sys interface of Xbox 360 controllers that `xinput1_4.dll` enumerates.
- `COROOM_KIND_VALUE` `CoroomKind`: hardware-key value with the kind of device.
- `COROOM_WATCHDOG_PERIOD_MS` 250: period of the watchdog timers, well below
  `COROOM_VHID_WATCHDOG_MS`. `COROOM_XUSB_PUMP_MS` 8: period of the `WAIT_FOR_INPUT` pump (a wired
  controller polls at 125 Hz).
- xusb22 IOCTL codes, `COROOM_XUSB_VERSION` and `COROOM_XUSB_STATE_SIZE` ([xusb](xusb.md)).

## contexts

- `COROOM_DEVICE_CONTEXT` (the WDF device context, `CoroomGetDeviceContext`, zeroed by the
  framework): `Kind`, and `Control` or `Xusb`, allocated with `malloc` for the device of that
  kind and freed in `CoroomEvtDeviceCleanup`.
- `COROOM_PAD`: one gamepad (a VHF device). `Control` back pointer and `Number` (index in
  `Pads`). Set and cleared only by the sequential I/O queue: `Vhf`, `Target`, `Descriptor`,
  `DescriptorLength`, `Numbered` (the descriptor uses report IDs). Protected by the control lock,
  because VHF callbacks read them: `Live` (created and not being destroyed), `Features` (the
  `CREATE` feature blob), `FeaturesLength`, `Neutral` and `NeutralLength` (0: no watchdog),
  `LastInput`, `LastInputLength`, `LastInputTick`, `Resting` (the watchdog put it at rest).
  Allocated buffers belong to the pad until it is destroyed.
- `COROOM_CONTROL_CONTEXT`: `Device`, `Lock`, `Watchdog` timer, `Pads[MAX_PADS]`, and, under
  `Lock`, the ring of `COROOM_OUTPUT_ENTRY` (header + data) for `TAKE_OUTPUT`: `Outputs`,
  `OutputHead` (oldest), `OutputCount`.
- `COROOM_XUSB_CONTEXT`: `Device`, `Lock`, `WaitQueue` (manual, parked `WAIT_FOR_INPUT`), `Pump`
  timer (completes one `WAIT_FOR_INPUT` per tick), `Watchdog` timer, `Slot` (from
  `CoroomSlot`), `Started` (`SelfManagedIoInit` ran: the interface state can change). Under
  `Lock`: `Owner` (the file object that activated it, or NULL), `VendorId`, `ProductId`, `State`,
  `PacketNumber`, `LastStateTick`, `Resting`, `Rumble` (the vibration games asked for).

## invariants

- Every buffer size is checked before the buffer is touched, and client data is copied before it
  is validated.
- Every device has one `WDFWAITLOCK` for its state. Calls that wait (`VhfDelete`) and request
  completions are never made with it held; VHF callbacks take it only to copy data.
  `VhfReadReportSubmit` is called with the control lock held: it does not wait and does not call
  back into the driver.
- A gamepad with a rest report, and an active Xbox 360 device, go back to rest when the client
  stops sending (`COROOM_VHID_WATCHDOG_MS`), so nothing stays pressed.
- Timers are created with `AutomaticSerialization = FALSE` and parented to the device; D0 entry
  starts them and D0 exit stops them, waiting for a callback in progress, so they do not run
  until the next D0 entry.

## device lifecycle (`coroomvhid.c`)

- `DriverEntry`: `WdfDriverCreate` with `CoroomEvtDeviceAdd`.
- `CoroomReadInitValue`: a DWORD of the device hardware key (`PLUGPLAY_REGKEY_DEVICE`) before
  `WdfDeviceCreate`; 0 and the error when it is missing.
- `CoroomEvtDeviceAdd`: reads `CoroomKind` (only `KIND_CONTROL` or `KIND_XUSB`) and, for an Xbox
  360 device, `CoroomSlot` (below `XUSB_SLOTS`); either missing or invalid fails with
  `STATUS_DEVICE_CONFIGURATION_ERROR`, which Device Manager shows. Sets the PnP/power callbacks
  and the file cleanup callback, creates the device and its `GUID_DEVINTERFACE_COROOM_VHID`
  interface, then `CoroomAddXusb` or `CoroomAddControl`. The control device is exclusive
  (`Exclusive = 1` in the INF): one client at a time, and its handle owns the gamepads.
- `CoroomEvtDeviceCleanup`: frees the kind context; the gamepads are gone by then (file cleanup,
  or the device was never opened).
- `CoroomEvtSelfManagedIoInit`: for an Xbox 360 device, marks it `Started` and sets its XUSB
  interface to whether it has an owner (the framework enables it at start).
- `CoroomEvtSelfManagedIoCleanup`: the device is going away; its gamepads and Xbox 360 slot go
  first, while their WDF objects still exist.
- `CoroomEvtFileCleanup`: the client closed its handle (or died). Control device: it owned every
  gamepad (exclusive), so all are destroyed and the output ring is emptied. Xbox 360 device: it is
  deactivated if this file was its owner.

## helpers (`bytes.c`)

- `CoroomCompleteWithBytes`: copies `Length` bytes to the request output buffer (failing if it is
  smaller) and sets the request information; the caller completes the request.
- `CoroomReadU16`, `CoroomWriteU16`, `CoroomWriteU32`: little-endian integers in byte buffers.
