# driver: design

## device stacks

```
coroom.exe --DeviceIoControl--> Root\coroomvhid  "coroom virtual gamepads" (exclusive)
                |                  coroomvhid.dll in WUDFHost.exe, over vhf.sys
                |                      | VhfCreate (VID/PID and descriptor of the guest)
                |                      v
                |                  HID\VID_2DC8&PID_6012...  the raw gamepad --> Steam, SDL,
                |                                                     DirectInput, Raw Input
                +-DeviceIoControl--> Root\coroomxusb x4  "coroom Xbox 360 controller"
                                   XUSB interface (only while active) --> XInput,
                                                                     Windows.Gaming.Input
```

- `Root\coroomvhid`: `WUDFRd.sys` (function driver) + `coroomvhid.dll` in `WUDFHost.exe`, over
  `vhf.sys` (lower filter). The DLL is the HID source driver: every gamepad is a VHF device
  (`VhfCreate`) with its own `WDFIOTARGET` opened on the stack below
  (`WdfIoTargetOpenLocalTargetByFile`), the user-mode way of giving VHF a file.
- `Root\coroomxusb`: `WUDFRd.sys` + `coroomvhid.dll`, an Xbox 360 controller (xusb22 IOCTLs), with
  no filters (Windows loads every service in `UpperFilters`, and a missing one stops the device
  with code 19).
- The kind of device comes from the `CoroomKind` DWORD of its hardware key, which the INF writes
  (`COROOM_VHID_KIND_*`). Both kinds expose the private interface `GUID_DEVINTERFACE_COROOM_VHID`.
- Both devices are root devices created once by `install.ps1`. The same INF sections serve
  Windows 10 22H2 and Windows 11; the only file of the package is the user-mode DLL.

## control device

`Root\coroomvhid`, one, class *System devices*. `coroom` opens it (it is exclusive: one program
at a time) and through its private interface asks for gamepads (`COROOM_VHID_IOCTL_CREATE`, with
VID/PID, version, descriptor, rest report and feature reports), sends them input reports and
collects the outputs (rumble, lights, modes) that the system writes to them. Each gamepad is a
child VHF device with its own container ID. Closing the handle (or `coroom` dying) removes all its
gamepads. Up to `COROOM_VHID_MAX_PADS` at a time.

## Xbox 360 devices

`Root\coroomxusb`, four (`COROOM_VHID_XUSB_SLOTS`, XInput has four user indexes), each with its
slot in `CoroomSlot`. Their XUSB interface (`GUID_DEVINTERFACE_COROOM_XUSB`, the xusb22 one) is
enabled only while `coroom` uses them, so games see no ghost gamepads. The client that activates
one owns it: no other program can send it states or read its rumble. Each keeps the last rumble a
game asked of it (`IOCTL_XUSB_SET_STATE`) until `coroom` reads it (`COROOM_VHID_IOCTL_XUSB_RUMBLE`,
every few ms) and sends it to the guest of that slot.

## what goes where

- A converted gamepad goes to the first free Xbox 360 device; with none left, to a generic HID
  gamepad ([descriptor](protocol.md#generic-gamepad-descriptor)).
- A raw HID gamepad goes to a VHF gamepad with its own identity.
- A raw wired Xbox gamepad goes to an Xbox 360 device with its VID/PID.
- **Features**: Windows reads the feature reports of the gamepad when enumerating it (for example
  the calibration of a DualSense); the driver answers with those the guest sent at connection,
  without a network round trip.
- **Watchdog**: `coroom` repeats the state of converted gamepads every 250 ms; after a second
  (`COROOM_VHID_WATCHDOG_MS`) without news the driver puts them at rest. Raw gamepads are
  repeated by the guest every 100 ms.
- **Permissions** (in the INF): the control device only for SYSTEM, administrators and the
  interactive user; the Xbox 360 devices for anyone (games open them), but their private commands
  only work for the client that activated them.

## what games see

| Gamepad | DirectInput, Raw Input, HID | SDL and Steam | XInput (XInput-only games) |
|---|---|---|---|
| Converted (Xbox 360) | As an Xbox 360 gamepad | Yes, as Xbox 360 | **Yes** |
| Raw (HID) | Yes, with its descriptor | Yes, as that gamepad (DualSense, Switch Pro...) | Through Steam Input |
| Wired Xbox, raw | As an Xbox 360 gamepad, with its VID/PID | Yes | **Yes** |
| Generic (no free Xbox 360) | Yes: 6 axes, 16 buttons and a hat | As a joystick (a gamepad with Steam Input) | Through Steam Input |

Raw gamepads always present as **USB**, even when the guest's one is on Bluetooth (SDL picks the
USB or Bluetooth mode of a DualSense or Switch Pro by bus). The rumble of the Xbox 360 devices goes
back to the guest as the state of its two motors, and the guest applies it to its gamepad
(whatever it is): with its `evdev` node on Linux and with `gilrs` on Windows.

## requirements

- Windows 11, or Windows 10 22H2; x64 or ARM64. One installation for both: `WUDFRd` as the
  device service and `vhf` as lower filter of the control device, both inbox.
- UMDF 2.31 (inbox in Windows 10 2004 to 22H2, the oldest supported system).
- Building: see [build](build.md).

## protocol versions

Protocol 4 (current) added `COROOM_VHID_IOCTL_XUSB_RUMBLE`. Protocol 3 moved the device class from
HIDClass to System. Protocol 2 had one root gamepad per slot (`Root\coroomvhid`, class HIDClass);
`install.ps1` removes those. Earlier versions were KMDF: `install.ps1` removes their driver
packages too, and `uninstall.ps1` their test-signing certificate. A new `coroom` with an older driver reports the
mismatch and does not use gamepads: after updating `coroom`, run `install.ps1` again with the
driver package of that version.
