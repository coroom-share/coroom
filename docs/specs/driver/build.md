# driver: build and signing

## requirements

Visual Studio 2022 or 2026 (or its Build Tools) with "Desktop development with C++", the
Spectre-mitigated libraries and the "Windows Driver Kit" component, plus the WDK and SDK of the
**same version** (10.0.26100 or later): installed, or restored as NuGet packages with
`nuget restore packages.config -PackagesDirectory packages` in `drivers/windows-vhid`
([package](package.md)). Or the **EWDK** (everything in one ISO, nothing installed): open its
environment (`LaunchBuildEnv.cmd`) and run `powershell` inside.

## usage

```powershell
.\build.ps1 -Sign                                # x64 and ARM64, Release, single-use certificate
.\build.ps1 -Platform x64 -Sign -Version 1.4.0   # DriverVer 1.4.0.0
```

Parameters: `-Platform` (`x64`, `ARM64`; both by default), `-Configuration` (`Release` default,
`Debug`), `-Version X.Y.Z` (the coroom version: `DriverVer` becomes `X.Y.Z.0`; without it,
stampinf picks one), `-Sign`, `-OutputDir` (default `out\`). Without `-Sign` the package is
unsigned and Windows does not install it.

The package of each platform ends in `out\x64\` and `out\ARM64\`: `coroomvhid.dll`, `.pdb`,
`.inf`, `.cat`, `.cer`, `install.ps1`, `uninstall.ps1`, `devices.ps1`, `setupapi.ps1`,
`README.md` and `coroom_vhid.h`. CI (`.github/workflows/driver.yml`) does the same on every pull
request, where it also installs the driver and runs the client test against it, and publishes the
packages with each version (`coroomvhid-<version>-x64.zip` and `-ARM64.zip`).

## steps (`build.ps1`)

`build.ps1` dot-sources `build-tools.ps1` (kit lookup and signing functions) and, per platform:

1. finds `VhfUm.lib` under `Lib\*\um\<arch>` of the kit roots (the NuGet WDK is not always among
   the project paths, it ships apart from the SDK) and runs MSBuild on the solution with
   `CoroomVhfLibDir` and `CoroomDriverVersion` (the DLL and the INF with `DriverVer` and the
   UMDF version);
2. picks the INF stampinf left (output or intermediate folder) with a numeric `DriverVer`, copies
   it with the DLL and PDB to the package, and requires `UmdfLibraryVersion = 2.31.0` (a newer one
   than the system's stops Windows from starting the device; see the vcxproj);
3. runs InfVerif: the basic validation (`/v`) must pass; the "Windows Driver" one (`/w`, package
   isolation) is only shown as a warning, because the INF adds the system service `WUDFRd` by
   hand (the same section serves Windows 10 and 11);
4. with `-Sign`, signs `coroomvhid.dll`;
5. runs Inf2Cat on a staging folder with only the INF and the (signed) DLL; on ARM64 Inf2Cat does
   not accept the generic `10_ARM64`, so Windows 10 22H2 and 11 are named
   (`10_VB_ARM64,10_CO_ARM64,10_NI_ARM64`), on x64 `10_X64`;
6. with `-Sign`, signs the catalog and exports only the public part (DER) as `coroomvhid.cer`,
   which `install.ps1` installs in the machine stores;
7. copies the scripts, the README and the header to the package.

## kit lookup (`build-tools.ps1`)

- `Find-MSBuild`: `msbuild.exe` in `PATH` (EWDK opened with `LaunchBuildEnv.cmd`), else
  `vswhere` for the latest Visual Studio with MSBuild.
- `Find-KitsRoot`: `WDKContentRoot` (EWDK) or `Program Files (x86)\Windows Kits\10`.
- `Get-KitRoots`: the NuGet packages in `packages\` (the `c\` folder inside each one) and the
  installed WDK or EWDK.
- `Find-KitTool`: a WDK or SDK tool of the newest version: in `PATH`, or under
  `bin\<version>\` or `tools\<version>\` for the host architecture or x86 (Inf2Cat is only x86).

## signing

Windows installs a driver package if its catalog (`coroomvhid.cat`) is signed with a certificate
that chains to a root trusted by the machine; if it is also in "Trusted Publishers", it installs
without asking. Microsoft signing (attestation or WHQL) only applies to kernel-mode code, and
`coroomvhid.dll` is user mode.

On every build, CI (`build.ps1 -Sign`):

1. creates a **new** self-signed certificate in the runner user's store
   (`New-EphemeralCertificate`): `CN=coroom (driver local)`, **code signing only** (EKU
   `1.3.6.1.5.5.7.3.3`, checked after creation), RSA 3072, SHA-256, valid ten years, private key
   **not exportable**;
2. signs `coroomvhid.dll`, creates the catalog with Inf2Cat and signs it (`Invoke-Sign`), both
   with an **RFC 3161 timestamp** (they stay valid after the certificate expires) from the first
   public server that works (DigiCert, Sectigo, Microsoft), and checks the signer and the
   timestamp;
3. leaves **only the public part**, `coroomvhid.cer`, in the package;
4. **deletes the certificate and its private key** (`Remove-EphemeralCertificate`, also on
   failure) and CI checks that nothing is left and that the package carries no keys.

The key exists only during that CI run: nobody (including whoever maintains coroom) can later sign
other code with the certificate that installers trust. Each package has its own certificate;
`install.ps1` checks that the `.cer` is the one that signed that `.cat` and `.dll` and is for code
signing only before installing it in "Trusted Root Certification Authorities" and "Trusted
Publishers", and `uninstall.ps1` removes it. To audit: the CI run that created it shows its
thumbprint in the log. `.\build.ps1 -Sign` repeats this locally with its own single-use
certificate.
