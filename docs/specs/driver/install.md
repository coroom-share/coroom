# driver: install and uninstall

Both scripts run in a PowerShell console opened as administrator (`Assert-Administrator`) and
dot-source `devices.ps1`, which dot-sources `setupapi.ps1`. The user guide is
`drivers/windows-vhid/README.md`.

## `install.ps1`

Usage: `.\install.ps1` from the package folder (the one with `coroomvhid.inf`), or
`.\install.ps1 -PackageDir .\out\x64`. Without `-PackageDir` it takes the script folder or
`out\<arch>` beside it, whichever has `coroomvhid.cat`.

1. Checks the package certificate (`Assert-CoroomPackageSignature`) and installs
   `coroomvhid.cer` in `Cert:\LocalMachine\Root` and `Cert:\LocalMachine\TrustedPublisher`
   unless already there. Its private key was deleted at the end of the build that created it:
   nobody can sign anything else with it.
2. Removes previous `coroomvhid.inf` packages from the driver store (also the KMDF one of old
   versions) and any coroom device (the root gamepads of earlier versions included).
3. Creates the control device `Root\coroomvhid` (gamepads are created and removed through it while
   coroom shares) and four `Root\coroomxusb`, Xbox 360 gamepads for XInput, each with its slot in
   the `CoroomSlot` value of its hardware key. Games only see the gamepads coroom is using.
4. Adds the package to the driver store and installs it:
   `pnputil /add-driver coroomvhid.inf /install`. Exit code 259 (`ERROR_NO_MORE_ITEMS`) is
   accepted: the package entered the store but no device changed driver (it already had this or a
   newer one), shown as a warning. Device permissions come from the INF.
5. Waits up to ten seconds for each created device to report `OK`, warns about those that do not
   and about a pending restart (3010), and suggests `coroom doctor`.

It does not touch test signing, Secure Boot or memory integrity (HVCI): the driver runs in user
mode (UMDF2) over `WUDFRd.sys` and `vhf.sys`, which are part of Windows and signed by Microsoft.

## `uninstall.ps1`

Usage: `.\uninstall.ps1 [-KeepCertificate]`, with `coroom` closed if it is hosting. Removes the
`Root\coroomvhid` and `Root\coroomxusb` devices (the virtual gamepads go with them), deletes the
package from the driver store (`pnputil /delete-driver oemNN.inf /uninstall /force`), and removes
from "Trusted Root Certification Authorities" and "Trusted Publishers" of the machine the coroom
package certificates: subject `CN=coroom (driver local)`, the test certificate of the KMDF
versions, and the one with the thumbprint of `coroomvhid.cer` when it is in the script folder.
`-KeepCertificate` keeps them (for example, to reinstall the same package right away). There is
nothing else to undo.

## `devices.ps1`

Shared functions of `install.ps1` and `uninstall.ps1`. It creates and removes the root devices with
SetupAPI, as `devcon install` / `devcon remove` do, so as not to depend on `devcon.exe` or
`devgen.exe` (they come with the WDK, not with Windows), and checks the certificate the package is
signed with.

Constants (the Rust tests check the first five against `coroom_vhid.h` and the INF):

- `$CoroomHardwareId`, `$CoroomXusbHardwareId`, `$CoroomSlotValue`, `$CoroomXusbSlots`: the same
  values as `COROOM_VHID_HARDWARE_ID`, `COROOM_VHID_XUSB_HARDWARE_ID`, `COROOM_VHID_SLOT_VALUE`
  and `COROOM_VHID_XUSB_SLOTS`.
- `$CoroomClassGuid`: class System, that of the INF since protocol 3 (HIDClass before).
- `$CoroomCertificateSubject`: the self-signed certificate CI (or `build.ps1 -Sign`) signs every
  package with; its private key is deleted at the end of that build.
- `$CoroomLegacyCertificateSubject`: the test certificate of the earlier KMDF versions, which
  `uninstall.ps1` also removes. Its value is the subject of that test certificate.
- `$CodeSigningOid`: `1.3.6.1.5.5.7.3.3`.

Functions:

- `Assert-Administrator`: throws unless the console runs as administrator.
- `Get-CoroomDevice`: coroom devices, present or not: the control one, the Xbox 360 ones and the
  root gamepads of earlier versions (also `Root\coroomvhid`, of class HIDClass).
- `Get-CoroomDriverPackage`: the driver packages (`oemNN.inf`) whose original name is
  `coroomvhid.inf`.
- `Get-CoroomCertificate -Store -Thumbprint`: coroom package certificates in a machine store, by
  subject or thumbprint.
- `Assert-CoroomPackageSignature -PackageDir`: checks that `coroomvhid.cer` exists, carries no
  private key, is self-signed with the coroom subject, is for code signing only, and is the signer
  of `coroomvhid.cat` and `coroomvhid.dll`; returns it. So `install.ps1` only trusts what signed
  this package.
- `Invoke-PnpUtil -Arguments -AlsoAccept`: runs `pnputil` and returns its exit code. 0 is fine,
  3010 (`ERROR_SUCCESS_REBOOT_REQUIRED`) is fine with a restart pending, codes in `-AlsoAccept`
  are accepted too; anything else throws.

## `setupapi.ps1`

Compiles (once per session, if the type is missing) the C# class `CoroomVhid.SetupApi` with
P/Invoke to `setupapi.dll` and `advapi32.dll`. `SP_PROPCHANGE_PARAMS` starts with the two fields of
`SP_CLASSINSTALL_HEADER` (`cbSize`, `InstallFunction`). Errors become `Win32Exception` with the
failing call and the system message.

- `CreateRootDevice(classGuid, deviceName, hardwareId, description, slotValue, slot)`: creates a
  root device `ROOT\<NAME>\NNNN` (`DICD_GENERATE_ID`) with that hardware ID (`REG_MULTI_SZ`: the ID
  and two NULs), registers it (`DIF_REGISTERDEVICE`), and writes the DWORD `slotValue = slot` in
  its hardware key (`Device Parameters`, `DIREG_DEV`), without a driver:
  `pnputil /add-driver ... /install` installs it afterwards. If writing the slot fails, the device
  is removed (`DIF_REMOVE`), because without its slot the driver would not start: nothing is left
  half done. Returns the instance ID.
- `RemoveDevice(instanceId)`: removes a device by instance ID (for example
  `ROOT\COROOMVHID\0000`) with `DIF_REMOVE`.
