# coroomvhid (Windows virtual gamepad driver)

## overview

Windows has no user-mode API to create a gamepad, so a Windows host needs a driver. `coroomvhid.dll`
(`drivers/windows-vhid/`) is a **UMDF2** driver that runs **in user mode** inside `WUDFHost.exe`,
with two kinds of root device:

- **Raw gamepads**: the guest's gamepad recreated on the host with its VID/PID, version and HID
  report descriptor, as a source driver of the **Virtual HID Framework** (`vhf.sys`, inbox), which
  creates and removes gamepads on the fly. Steam, SDL and games recognise it as that gamepad
  (DualSense, Switch Pro and other HID gamepads), with its extra buttons; rumble and lights go back to the
  guest's gamepad.
- **Xbox 360 gamepads** (four, for XInput): **converted** gamepads go to them, so games that only
  use XInput see them too, and a guest's wired Xbox gamepad keeps its VID/PID. They answer the
  `xusb22` IOCTLs like a wired controller, and the rumble games ask of them (`XInputSetState`)
  goes back to the guest's gamepad. The undocumented layouts follow HIDMaestro (MIT License,
  Copyright (c) hifihedgehog, `driver/companion.c`), which checked them against a wired Xbox 360
  controller.

`coroom host` uses it on its own: allowing a slot (`allow N pad SLOT`) gives the guest its gamepad;
denying it, or closing `coroom` (even killed), removes the gamepad. Without the driver, `coroom` on
Windows still offers keyboard and mouse, and `--gamepad-to-keys` turns gamepads into keys.

What is **not** needed:

- **No test signing and no change to Windows security**: Secure Boot and memory integrity (HVCI)
  stay on and `bcdedit` is not touched (a Rust test checks that `devices.ps1` and `install.ps1`
  never mention `bcdedit` or `testsigning`). Kernel-mode code signing does not apply to a
  user-mode driver: the only kernel components are `WUDFRd.sys` and `vhf.sys`, inbox and signed by
  Microsoft.
- **No payment to Microsoft or a certificate authority**: the package only needs a catalog signed
  with a certificate the machine trusts; CI creates that certificate on every build and
  `install.ps1` installs it ([signing](driver/build.md#signing)).
- **No closed code**: the driver, the scripts and the CI that builds and signs it are in the
  repository.

It runs in user mode: a bug ends that `WUDFHost.exe` host process, not the system, and the binary
needs no kernel-mode signature, only a driver package catalog trusted on the machine.

The user guide (install, uninstall, troubleshooting) is `drivers/windows-vhid/README.md`, shipped in
every package; the Rust client is `coroom-input` `inject::windows_vhid`
([windows-vhid](input/windows-vhid.md)).

| Part | Contents | Spec |
|---|---|---|
| model | device stacks, what goes where, what games see | [design](driver/design.md) |
| `coroom_vhid.h` | public interface: constants, IOCTLs, structures | [protocol](driver/protocol.md) |
| `report_descriptor.inc` | generic gamepad report descriptor | [protocol](driver/protocol.md#generic-gamepad-descriptor) |
| `driver.h`, `*.c` | source layout, contexts, locks, invariants | [sources](driver/sources.md) |
| control device | pads, inputs, outputs, features, watchdog | [control](driver/control.md) |
| Xbox 360 devices | xusb22 IOCTLs, state, rumble, pump | [xusb](driver/xusb.md) |
| `coroomvhid.inf`, project files | package, registry, security, MSBuild | [package](driver/package.md) |
| `build.ps1`, `build-tools.ps1` | build, InfVerif, signing, packaging | [build](driver/build.md) |
| `install.ps1`, `uninstall.ps1`, `devices.ps1`, `setupapi.ps1` | install and uninstall | [install](driver/install.md) |
| CI and manual checks | what is tested, what is not | [testing](driver/testing.md) |
