# driver: testing

## Rust tests on every platform

`coroom-input` (`inject/windows_vhid/tests/`) reads `coroom_vhid.h`, `driver.h`,
`report_descriptor.inc`, `coroomvhid.inf`, `devices.ps1` and `install.ps1` with `include_str!` and
checks field by field that the Rust client says the same: constants, IOCTL codes, sizes, hardware
IDs, the interface GUID (in the header and in the `DEFINE_GUID` of `driver.h`), the INF models,
registry values and security, the script constants, that the scripts never touch test signing,
and the generic descriptor bytes against the report layout.

## CI on Windows

`.github/workflows/driver.yml` builds and signs the x64 and ARM64 packages and checks that the
signing certificate is gone, that the package carries no private keys, and that the DLL and
catalog are signed with `coroomvhid.cer` and timestamped.

The job "Installed driver test (x64)", on every pull request, installs the x64 package on a
Windows Server 2025 runner with `install.ps1`, checks that the control device and the four Xbox
360 devices start, and runs `crates/input/tests/windows_driver.rs` with the coroom client: a second
client cannot open the driver; a converted gamepad is an Xbox 360 that XInput sees with the
buttons sent and whose rumble (`XInputSetState`) comes back to the client; a raw one appears as HID
with its VID/PID, answers its features with the guest's, delivers its reports and returns the
outputs Windows writes to it; with no free Xbox 360 the generic one appears; on close no gamepad
is left. Then `uninstall.ps1`, checking that no device, package or certificate is left. On
failure it dumps the devices, the UMDF and PnP event logs and `setupapi.dev.log`.

## manual checks

What CI does not see (no games, no Steam, no physical gamepads, no desktop Windows), on Windows 11
and on Windows 10 22H2, with Secure Boot and memory integrity on:

1. `install.ps1` without errors or warnings, and `coroom doctor`.
2. **Converted**: `coroom host --auto-allow pad` and a guest with a gamepad set to "Converted to
   Xbox 360": `joy.cpl` shows an Xbox 360 gamepad that moves axes, buttons and d-pad; a game that
   only uses XInput uses it without Steam, and its rumble reaches the guest's gamepad (also with a
   Windows.Gaming.Input game).
3. **Raw**: a guest with a DualSense, a Switch Pro or another HID gamepad set to "Raw": `joy.cpl` shows it
   by name; Steam recognises it as that gamepad (Settings, Controller) with its extra buttons; a
   game's rumble reaches the guest's gamepad.
4. A guest with a wired Xbox gamepad set to "Raw": XInput sees it with its VID/PID.
5. `deny 1 pad`: its gamepad disappears. `kick 1`, the same. With a button held, kill `coroom`
   (`taskkill /f /im coroom.exe`): the gamepads disappear and nothing stays pressed.
6. Two `coroom host` at once: the second says another program is using the driver.
7. `uninstall.ps1`, and check that no device, package or certificate is left (`certlm.msc`).
8. With the WDF verifier on for `coroomvhid.dll` (`WdfVerifier.exe` of the WDK), repeat 2 to 5
   and disable and enable the control device with `coroom` open: `WUDFHost.exe` must not end.

Write the results (Windows version, architecture, gamepads, games) in an issue.

## unverified

- **On a desktop machine** (the list above): CI tests on Windows Server 2025 x64, without games or
  Steam; ARM64 is only built.
- **The xusb22 IOCTLs**: undocumented; they follow HIDMaestro. XInput accepts them in CI (state,
  buttons and the rumble of `XInputSetState`); the rumble Windows.Gaming.Input sends is untested.
- **Gamepads that query the PC**: a Switch Pro sends subcommands and expects answers in input
  reports; today those reach the guest's gamepad as outputs and its answer comes back as one more
  report, with the network latency. A gamepad that does not tolerate it goes converted.
- **Smart App Control** (Windows 11) blocks code without a trusted signature or reputation. It is
  unknown whether it trusts a driver DLL signed with a certificate that is only a trusted root on
  that machine; if it blocks it, the devices will not start with Smart App Control on.
- **Kernel-mode anti-cheat**: some detect and reject virtual devices (these do not hide: they are
  root devices with their name).
- **The INF** and its InfVerif `/w` pass (shown as a warning).
