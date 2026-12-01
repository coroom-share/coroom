# coroom-input: raw HID

## hidraw (Linux, feature `linux-portal`)

The guest's physical gamepad read raw on Linux (`/dev/hidrawN`), to send it as is.

- `find(sys, dev, vendor, product, used)` looks in sysfs (`/sys/class/hidraw`) for the node of the
  gamepad `gilrs` reads, by VID/PID, and keeps the interface whose descriptor declares a gamepad (a
  gamepad can have several interfaces; a receiver may put a mouse interface first). Name, bus,
  version and descriptor come from there and are read without permissions. `used` excludes nodes
  already in use (an identical gamepad in another slot). `sys` is `SYS_HIDRAW` and `dev` is `/dev`
  (others in tests).
- `HidrawDevice` opens the node (that does need permission: Steam's udev rules give it for many
  gamepads; otherwise `HIDRAW_HELP`), reads the feature reports the descriptor declares
  (`HIDIOCGFEATURE`) and then every input report as is; it writes the output reports the host sends
  (rumble, lights).
- `is_xpad(sys, vendor, product)`: a wired Xbox gamepad has no `hidraw` (`xpad` drives it); it goes
  with its usual events and identity. `sys` is `SYS_INPUT`; the driver is read from
  `device/driver`.

Items:

- `SYS_HIDRAW` (`/sys/class/hidraw`), `SYS_INPUT` (`/sys/class/input`), `HIDRAW_HELP`: how to give
  read access to the raw gamepad (the distribution's udev rules for game controllers, or a rule for
  the gamepad with `TAG+="uaccess"`, then reconnect it). No message names an app or a store.
- `HidrawInfo { node, name, bus, vendor, product, version, descriptor, summary }`: a node with what
  sysfs says. `bus` is `BUS_USB` = 3 or `BUS_BLUETOOTH` = 5; `name` is `HID_NAME`; `version` is that
  of the input device hanging from it (`device/input/inputN/id/version`), if any; `summary` is what
  the descriptor declares.
- `HID_ID=0003:00002DC8:00006012` gives bus, VID and PID.
- `HIDIOCGFEATURE(512)` is `_IOC(_IOC_READ | _IOC_WRITE, 'H', 0x07, 512)`, i.e.
  `(3 << 30) | (512 << 16) | ('H' << 8) | 7` (checked by a test).
- `HidrawDevice::open(node)`: opens for reading reports and writing outputs. `read_features(summary)`
  reads the declared feature reports (those that fail are skipped). `try_clone()`: another handle of
  the same node (read in one thread, write in another). `read_report(buffer, timeout_ms)`: waits for
  an input report, `Ok(None)` if none arrived. `write_output(data)`: `data[0]` is the report number
  (0 if the descriptor does not use them; the kernel then does not send it to the gamepad), as
  `hidraw` requires. A disconnected gamepad is reported as such.

## hidwin (Windows)

The guest's physical gamepad read raw on Windows, with the same shape as `hidraw`.

- `find(vendor, product)` looks with `hidapi` for the HID collection of the gamepad `gilrs` reads by
  VID/PID whose usage is a gamepad one (Generic Desktop page `0x01`, usages Game Pad `0x05`,
  Joystick `0x04` or Multi-axis `0x08`) and whose descriptor comes from the gamepad itself
  (`HidOrigin`). It scans every collection of the vendor, also with another PID: a wheel that
  switched mode comes back with another one. Windows does not give the report descriptor in user
  mode: `hidapi` rebuilds it from the preparsed data, equivalent to the original for whoever reads it
  (same reports, fields and sizes). The name is built like Linux names a USB gamepad (manufacturer
  and product), and the version is the USB `bcdDevice` (the one host drivers use to recognise the
  model, such as `hid-logitech` with wheels): Windows puts it in the `REV_` of the parent's hardware
  ids and, almost always, in `VersionNumber` too.
- `HidOrigin { parent, class, service, hardware_ids }` (parent instance, setup class, driver service if Windows gives it, hardware ids): who publishes a collection, by the setup
  class of its parent device in the device tree. If the parent is of the HID class, a transport
  minidriver (USB, Bluetooth…) publishes the gamepad's own descriptor: it is the gamepad and goes as
  is. Any other class means another driver built it: the DirectInput copy that `xusb22` or `xboxgip`
  add to an XInput gamepad (triggers on one axis, no Guide, no outputs), which is not the gamepad and
  never goes as is. `of(path)` reads it with CfgMgr32 (`None` if not found), `usb_revision()` gives
  the `bcdDevice` of the parent hardware ids (`USB\VID_046D&PID_C24F&REV_0111&MI_00`), which does not
  always match HID's `VersionNumber`, and `from_device()` says whether the parent is of the HID
  class.
- Properties are requested twice, size then value, in 16-bit units aligned to read them as strings;
  strings end at the first 0 and `REG_MULTI_SZ` lists are separated by 0 and end with two.
- `HidwinInfo { path, name, bus, vendor, product, version, descriptor, summary }`; `bus` uses the
  Linux values (`BUS_USB` = 3, `BUS_BLUETOOTH` = 5).
- `is_xinput(vendor, product)`: XInput sees the gamepad when Windows marks one of its collections as
  XInput (`gamepad::is_xinput_path`). An XInput gamepad without its own collection goes with its
  usual events and identity, as Xbox 360.
- `controllers(previous)`: every gamepad HID collection as a `HidController` for the seen list: the
  hash of its path, VID, PID, name, bus and whether the gamepad itself provides it. Only the directly
  read family is probed (`find` plus opening it); a collection that opened in `previous` is not
  opened again.
- `snapshot()`: for diagnostics, the gamepad HID collections connected now (vendor, product, path),
  to see arrivals and departures even when `gilrs` does not report them. `report()`: every gamepad
  collection connected, who publishes it and how it would go.
- `HidwinDevice`: opens the collection shared (Steam or the game may have it open, and each gets its
  own copy of the reports), reads the declared feature reports, every input report as is and writes
  the host output reports (report id first, 0 if the descriptor does not use them). Same methods as
  `HidrawDevice`.
- `HIDWIN_HELP`: the gamepad cannot be opened raw and goes converted; if another app that manages
  controllers is open, close it (it can change the gamepad mode) and reconnect.

## hidtrace

Diagnostics of raw gamepads on both sides. With `COROOM_HID_TRACE=1` it logs (target `coroom::hid`,
level `info`, so it also reaches the log file) what is needed to see why a gamepad does not work on
the host:

- on the guest: every vendor HID collection (VID/PID, Windows `VersionNumber`, manufacturer and
  product strings, the parent's real USB revision `REV_xxxx`, usage, who publishes it), the
  descriptor (length, fingerprint and hex), device arrivals and departures, every raw reopen, and what
  the host asks to write to the gamepad;
- on the host: every field of `UHID_CREATE2`, the descriptor, the first input reports, every kernel
  event (`START`, `OPEN`, `OUTPUT`, `GET_REPORT`, `SET_REPORT`…) and which driver took the device.

Without the variable it costs nothing: `enabled()` reads it once (a value that is neither empty nor
`0` enables it).

- `REPORTS` (32): input reports logged per gamepad (the first ones). `OUTPUTS` (64): output reports
  logged per gamepad (the first ones; errors, all).
- `hid_trace!`: logs to `coroom::hid` when enabled.
- `hex(data)`: bytes in hex separated by spaces.
- `hash(data)`: 64-bit FNV-1a of some bytes (the identity of a collection path).
- `fingerprint(data)`: short fingerprint of a descriptor to compare it between sides (64-bit FNV-1a;
  not cryptographic, only to see whether two descriptors are the same).
- `usb_revision(ids)`: the USB revision (`bcdDevice`) Windows puts in hardware ids
  (`USB\VID_046D&PID_C24F&REV_0111&MI_00`): the first one that appears.
