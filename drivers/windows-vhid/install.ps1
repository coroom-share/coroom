[CmdletBinding()]
param(
    [string] $PackageDir
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'devices.ps1')

Assert-Administrator

if (-not $PackageDir) {
    $arch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'ARM64' } else { 'x64' }
    $candidates = @($PSScriptRoot, (Join-Path $PSScriptRoot "out\$arch"))
    $PackageDir = $candidates | Where-Object { Test-Path (Join-Path $_ 'coroomvhid.cat') } | Select-Object -First 1
    if (-not $PackageDir) {
        throw "Package not found (coroomvhid.inf + .dll + .cat + .cer): download it from the release or build it with .\build.ps1 -Sign, or pass -PackageDir."
    }
}
$PackageDir = (Resolve-Path $PackageDir).Path
$inf = Join-Path $PackageDir 'coroomvhid.inf'
if (-not (Test-Path $inf)) {
    throw "$inf does not exist."
}
Write-Host "Package: $PackageDir"

$certificate = Assert-CoroomPackageSignature -PackageDir $PackageDir
Write-Host "Package certificate: $($certificate.Subject), thumbprint $($certificate.Thumbprint), valid until $($certificate.NotAfter.ToString('yyyy-MM-dd'))"
foreach ($store in 'Cert:\LocalMachine\Root', 'Cert:\LocalMachine\TrustedPublisher') {
    if (Test-Path (Join-Path $store $certificate.Thumbprint)) {
        Write-Host "  already in $store"
    } else {
        Write-Host "  installing into $store"
        Import-Certificate -FilePath (Join-Path $PackageDir 'coroomvhid.cer') -CertStoreLocation $store | Out-Null
    }
}

foreach ($package in @(Get-CoroomDriverPackage)) {
    Write-Host "Removing the previous package $($package.Driver) ($($package.Version))"
    Invoke-PnpUtil -Arguments @('/delete-driver', $package.Driver, '/uninstall', '/force') | Out-Null
}

foreach ($device in @(Get-CoroomDevice)) {
    Write-Host "Removing the device $($device.InstanceId)"
    [CoroomVhid.SetupApi]::RemoveDevice($device.InstanceId)
}

$created = @()
$created += [CoroomVhid.SetupApi]::CreateRootDevice($CoroomClassGuid, 'coroomvhid', $CoroomHardwareId,
    'coroom virtual gamepads', $CoroomSlotValue, [uint32]0)
for ($slot = 0; $slot -lt $CoroomXusbSlots; $slot++) {
    $created += [CoroomVhid.SetupApi]::CreateRootDevice($CoroomClassGuid, 'coroomxusb', $CoroomXusbHardwareId,
        "coroom Xbox 360 controller $($slot + 1)", $CoroomSlotValue, [uint32]$slot)
}
foreach ($id in $created) {
    Write-Host "Created $id"
}

Write-Host 'Installing the driver (pnputil)'
$code = Invoke-PnpUtil -Arguments @('/add-driver', $inf, '/install') -AlsoAccept @(259)
if ($code -eq 259) {
    Write-Warning 'pnputil updated no device: was this version of the driver (or a newer one) already installed?'
}

$failed = $false
foreach ($id in $created) {
    $status = $null
    for ($try = 0; $try -lt 20 -and $status -ne 'OK'; $try++) {
        $status = (Get-PnpDevice -InstanceId $id -ErrorAction SilentlyContinue).Status
        if ($status -ne 'OK') {
            Start-Sleep -Milliseconds 500
        }
    }
    Write-Host "$id, status $status"
    if ($status -ne 'OK') {
        $failed = $true
    }
}

if ($failed) {
    Write-Warning 'Some device did not start: check its status in Device Manager (System devices, "coroom virtual gamepads" and "coroom Xbox 360 controller") and README.md, "Troubleshooting".'
}
if ($code -eq 3010) {
    Write-Warning 'Windows asks for a restart to finish the installation.'
}
Write-Host 'Done. Check with: coroom doctor (it must say "gamepads: coroomvhid driver").'
