# coroom virtual gamepad driver for Windows (`coroomvhid.dll`)

Windows has no user-mode API to create a gamepad, so a Windows host needs this driver to give
guests their gamepads. It is a **UMDF2** driver that runs **in user mode**: it needs no test
signing, Secure Boot and memory integrity stay on, and nothing is paid to Microsoft or a
certificate authority. It provides:

- **Raw gamepads**: the guest's gamepad recreated with its identity and HID descriptor, through the
  Virtual HID Framework. Steam, SDL and games see it as that gamepad, and rumble and lights go back
  to the guest.
- **Four Xbox 360 gamepads** for XInput: converted gamepads go there, so XInput-only games see
  them too, and the rumble games ask for goes back to the guest.

`coroom host` uses it on its own. Without it, `coroom` on Windows still offers keyboard and mouse,
and `--gamepad-to-keys` turns gamepads into keys.

Requirements: Windows 11 or Windows 10 22H2, x64 or ARM64.

The design, protocol, build, signing and tests are specified in `docs/specs/driver.md` and
`docs/specs/driver/` of the coroom repository.

## Install

In a PowerShell console opened as administrator, from the folder of the unzipped package:

```powershell
.\install.ps1
```

It checks the certificate that signed the package and trusts it on this machine, removes earlier
coroom driver packages and devices, creates the control device and the four Xbox 360 devices, and
runs `pnputil /add-driver coroomvhid.inf /install`.

`coroom doctor` must then say "gamepads: coroomvhid driver (protocol 4): raw gamepads (HID) and 4
Xbox 360 gamepads". In Device Manager, under "System devices", there are "coroom virtual gamepads"
and four "coroom Xbox 360 controller"; the guests' gamepads come and go while `coroom` shares.

**When updating coroom, run `install.ps1` again** with the driver package of that version: a new
`coroom` with an older driver says so and does not use gamepads.

## Uninstall

In an administrator console, with `coroom` closed:

```powershell
.\uninstall.ps1
```

It removes the devices (and with them the gamepads), deletes the package from the driver store and
removes the coroom certificates from the machine stores. There is nothing else to undo.
`-KeepCertificate` keeps the certificates.

## Build

```powershell
.\build.ps1 -Sign
```

Needs Visual Studio 2022 or 2026 with the Windows Driver Kit component and the WDK (or the EWDK);
see `docs/specs/driver/build.md`.

## Troubleshooting

| Symptom | Cause and fix |
|---|---|
| `coroom doctor`: "the coroomvhid driver is not installed or is disabled" | Run `install.ps1`; in Device Manager, "System devices", "coroom virtual gamepads" must be enabled and without a warning |
| `install.ps1`: "... is not signed with coroomvhid.cer" | The package is incomplete or mixed (each package has its own certificate): unzip the release again |
| `pnputil` rejects the package for its signature, or the device has code **52** | The package certificate is not in "Trusted Root Certification Authorities" and "Trusted Publishers" of the machine: run `install.ps1` again |
| The device has code **10** or **31** | `WUDFHost.exe` could not load the driver: check the event log *Microsoft-Windows-DriverFrameworks-UserMode/Operational* (and, with Smart App Control, *CodeIntegrity/Operational*) and report it in an issue |
| "the installed coroomvhid driver speaks protocol version N" | The driver and `coroom` are from different versions: install the driver that comes with your `coroom` |
| "another program is using it" | Another `coroom host` is open (the control device takes one program at a time) |
| "Windows did not accept the gamepad descriptor" | The guest's gamepad goes converted: report the gamepad (`coroom doctor` on the guest) in an issue |
| "no free Xbox 360 gamepad left" | There are more than four raw wired Xbox gamepads: the rest go converted |
| The gamepad shows in `joy.cpl` but the game does not use it | The game only uses XInput and the gamepad is raw (HID): set it to "Converted to Xbox 360" or launch the game from Steam with Steam Input |

## Files

| File | What it is |
|---|---|
| `coroomvhid.dll`, `coroomvhid.inf`, `coroomvhid.cat`, `coroomvhid.cer` | The driver package and the public part of the certificate that signed it |
| `install.ps1`, `uninstall.ps1`, `devices.ps1`, `setupapi.ps1` | Install and uninstall |
| `coroom_vhid.h` | Public interface of the driver |
