[CmdletBinding()]
param(
    [switch] $KeepCertificate
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
. (Join-Path $PSScriptRoot 'devices.ps1')

Assert-Administrator

$devices = @(Get-CoroomDevice)
foreach ($device in $devices) {
    Write-Host "Removing the device $($device.InstanceId)"
    [CoroomVhid.SetupApi]::RemoveDevice($device.InstanceId)
}
if ($devices.Count -eq 0) {
    Write-Host "No $CoroomHardwareId or $CoroomXusbHardwareId devices."
}

$packages = @(Get-CoroomDriverPackage)
foreach ($package in $packages) {
    Write-Host "Deleting the package $($package.Driver) from the driver store"
    Invoke-PnpUtil -Arguments @('/delete-driver', $package.Driver, '/uninstall', '/force') | Out-Null
}
if ($packages.Count -eq 0) {
    Write-Host 'No coroomvhid.inf packages in the driver store.'
}

if ($KeepCertificate) {
    Write-Host 'Keeping the certificates (-KeepCertificate).'
} else {
    $thumbprints = @()
    $cer = Join-Path $PSScriptRoot 'coroomvhid.cer'
    if (Test-Path $cer) {
        $thumbprints += [Security.Cryptography.X509Certificates.X509Certificate2]::new($cer).Thumbprint
    }
    $removed = 0
    foreach ($store in 'Cert:\LocalMachine\Root', 'Cert:\LocalMachine\TrustedPublisher') {
        foreach ($certificate in @(Get-CoroomCertificate -Store $store -Thumbprint $thumbprints)) {
            Write-Host "Removing the certificate $($certificate.Subject) ($($certificate.Thumbprint)) from $store"
            Remove-Item $certificate.PSPath
            $removed++
        }
    }
    if ($removed -eq 0) {
        Write-Host 'No coroom certificates in the machine stores.'
    }
}

Write-Host 'Done.'
