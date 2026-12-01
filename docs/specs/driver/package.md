# driver: package and project files

## `coroomvhid.inf`

Installs `coroomvhid.dll` on the root devices `install.ps1` creates. `WUDFRd.sys` (inbox) is the
function driver of both and loads the DLL in `WUDFHost.exe`; `vhf.sys` (inbox) is the lower filter
of the control device. Both are inbox drivers signed by Microsoft; the only file of the package
is the user-mode DLL. `build.ps1` fills in `DriverVer` and `$UMDFVERSION$` (stampinf) and creates
the catalog (Inf2Cat).

- `[Version]`: class `System` (`{4d36e97d-e325-11ce-bfc1-08002be10318}`), catalog
  `coroomvhid.cat`, `PnpLockdown = 1`.
- Models (`NT$ARCH$.10.0...19041`): `%ControlDesc%` for `Root\coroomvhid`, `%XusbDesc%` for
  `Root\coroomxusb`. Files go to `%13%` (driver store).
- Control device (`CoroomControl`):
  - `LowerFilters` = `vhf` (`0x00010008`: `FLG_ADDREG_TYPE_MULTI_SZ | FLG_ADDREG_APPEND`), below
    the reflector, with `VhfMode` = 1 (its user-mode mode).
  - `CoroomKind` = 0.
  - `Exclusive` = 1: one handle at a time (the client's); closing it removes its gamepads.
  - `Security` `D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)`: only SYSTEM, administrators and the
    interactive user can open it (a Rust test checks this string).
  - `AddService = WUDFRd,0x000001fa`: the flags include `0x2` (`SPSVCINST_ASSOCSERVICE`), so
    `WUDFRd.sys` is the function driver.
  - `.Wdf`: `UmdfService`, `UmdfServiceOrder`, `UmdfHostProcessSharing = ProcessSharingDisabled`.
- Xbox 360 devices (`CoroomXusb`): `CoroomKind` = 1; `Security`
  `D:P(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;WD)`: games open them as any user (XInput); the private
  IOCTLs only work for the client that activated the slot. `.Wdf` also sets
  `UmdfKernelModeClientPolicy = AllowKernelModeClients`, `UmdfFileObjectPolicy =
  AllowNullAndUnknownFileObjects`, `UmdfMethodNeitherAction = Copy`, `UmdfFsContextUsePolicy =
  CanUseFsContext2`. No filters (see [design](design.md)).
- `CoroomVhid_WudfRd_Service`: `ServiceType = 1` (`SERVICE_KERNEL_DRIVER`), `StartType = 3`
  (`SERVICE_DEMAND_START`), `ErrorControl = 1` (`SERVICE_ERROR_NORMAL`), `%12%\WUDFRd.sys`.
- `CoroomVhid_UmdfService`: `UmdfLibraryVersion = $UMDFVERSION$`, `%13%\coroomvhid.dll`.
- Strings (Device Manager): provider and manufacturer `coroom`; disk `coroom virtual gamepad
  driver`; control device `coroom virtual gamepads`; Xbox 360 devices `coroom Xbox 360
  controller`.

The Rust tests check the model lines, `Class = System`, the `LowerFilters`, `CoroomKind` and
`ServiceBinary` lines, and that the package carries no kernel driver (`.sys = 1`).

## `coroomvhid.vcxproj`

The project settings of Microsoft's vhidmini2 UMDF2 sample
(`hid/vhidmini2/driver/umdf2/VhidminiUm.vcxproj`) plus `VhfUm.lib`: configurations Debug and
Release for x64 and ARM64, `DriverType` UMDF, `WindowsUserModeDriver10.0` toolset, DLL, Spectre
mitigation, `/W4 /WX` and linker warnings as errors, static CRT (`MultiThreaded`, so the DLL does
not depend on the Visual C++ redistributable), `mincore.lib` and `VhfUm.lib`. Output in
`build\<platform>\<configuration>\`, intermediates in `build\obj\`.

- `UMDF_VERSION_MAJOR` 2, `UMDF_VERSION_MINOR` 31: the version inbox in Windows 10 2004-22H2, the
  oldest system supported. It goes after `Microsoft.Cpp.Default.props`: set before, the WDK props
  replace it with the latest of the kit (2.35 in 10.0.28000), stamped as `UmdfLibraryVersion`, and
  older Windows refuse to start the device. `build.ps1` checks the stamped INF.
- MSBuild compiles the DLL and stamps the INF (`DriverVer`, `$UMDFVERSION$`); `build.ps1` then
  verifies the INF, signs the DLL, creates the catalog with Inf2Cat and signs it, so
  `SignMode = Off`, `EnableInf2cat = false` and `SkipPackageVerification = true` here.
- `CoroomVhfLibDir`: the folder of `VhfUm.lib` (`Lib\<version>\um\<arch>` of the WDK), passed by
  `build.ps1`.
- `CoroomDriverVersion`: when `build.ps1` passes it, the INF `TimeStamp` (`DriverVer`) is the
  coroom version; otherwise stampinf makes one.
- Every `.c` of the driver is a `ClCompile` item; the headers are `ClInclude`,
  `report_descriptor.inc` is `None`.

Needs Visual Studio 2022 or 2026 (or its Build Tools) with the Windows SDK and the WDK of the same
version (10.0.26100 or later) and its Visual Studio extension, or the EWDK.

## `Directory.Build.props` and `packages.config`

The WDK and Windows SDK as NuGet packages (the official distribution since WDK 10.0.26100):
headers, libraries and tools (stampinf, inf2cat, infverif) for both platforms, with the version
pinned in `packages.config`. `nuget restore packages.config -PackagesDirectory packages` fills
`packages\`, and `Directory.Build.props` imports their props the same way the official driver
samples do. Every import is conditional on the package being present, so a build without
`packages\` falls back to the installed WDK or the EWDK. `CoroomWdkNuGetVersion` must match
`packages.config`. The MSBuild driver toolset itself (`WindowsUserModeDriver10.0`) still comes
from the Visual Studio "Windows Driver Kit" component.

## `coroomvhid.sln`

One project, four solution configurations (Debug/Release for x64/ARM64). The
`# Visual Studio Version` comment line is omitted; Visual Studio and MSBuild do not need it.
