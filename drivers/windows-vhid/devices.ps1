Set-StrictMode -Version Latest

$CoroomHardwareId = 'Root\coroomvhid'
$CoroomXusbHardwareId = 'Root\coroomxusb'
$CoroomSlotValue = 'CoroomSlot'
$CoroomXusbSlots = 4
$CoroomClassGuid = [Guid]'4d36e97d-e325-11ce-bfc1-08002be10318'
$CoroomCertificateSubject = 'CN=coroom (driver local)'
$CoroomLegacyCertificateSubject = 'CN=coroom test driver signing (do not distribute)'
$CodeSigningOid = '1.3.6.1.5.5.7.3.3'

. (Join-Path $PSScriptRoot 'setupapi.ps1')

function Assert-Administrator {
    $principal = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if (-not $principal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'This needs a PowerShell console opened as administrator.'
    }
}

function Get-CoroomDevice {
    Get-PnpDevice -ErrorAction SilentlyContinue |
        Where-Object { $_.HardwareID -contains $CoroomHardwareId -or $_.HardwareID -contains $CoroomXusbHardwareId }
}

function Get-CoroomDriverPackage {
    Get-WindowsDriver -Online -ErrorAction SilentlyContinue |
        Where-Object { (Split-Path -Leaf $_.OriginalFileName) -ieq 'coroomvhid.inf' }
}

function Get-CoroomCertificate {
    param(
        [Parameter(Mandatory)] [string] $Store,
        [string[]] $Thumbprint = @()
    )
    Get-ChildItem $Store | Where-Object {
        $_.Subject -eq $CoroomCertificateSubject -or
        $_.Subject -eq $CoroomLegacyCertificateSubject -or
        $Thumbprint -contains $_.Thumbprint
    }
}

function Assert-CoroomPackageSignature {
    param([Parameter(Mandatory)] [string] $PackageDir)
    $cerPath = Join-Path $PackageDir 'coroomvhid.cer'
    if (-not (Test-Path $cerPath)) {
        throw "The package has no coroomvhid.cer (the certificate it is signed with). Use a CI package or build with .\build.ps1 -Sign."
    }
    $certificate = [Security.Cryptography.X509Certificates.X509Certificate2]::new($cerPath)
    if ($certificate.HasPrivateKey) {
        throw 'coroomvhid.cer carries a private key: it is not a coroom package. Not installing.'
    }
    if ($certificate.Subject -ne $CoroomCertificateSubject -or $certificate.Subject -ne $certificate.Issuer) {
        throw "coroomvhid.cer is not the self-signed certificate of coroom ('$($certificate.Subject)'). Not installing."
    }
    $eku = @($certificate.Extensions | Where-Object { $_ -is [Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension] })
    $usages = @($eku | ForEach-Object { $_.EnhancedKeyUsages } | ForEach-Object { $_.Value })
    if ($usages.Count -ne 1 -or $usages[0] -ne $CodeSigningOid) {
        throw "coroomvhid.cer must be for code signing only (EKU $CodeSigningOid) and it is for: $($usages -join ', '). Not installing."
    }
    foreach ($file in 'coroomvhid.cat', 'coroomvhid.dll') {
        $path = Join-Path $PackageDir $file
        if (-not (Test-Path $path)) {
            throw "$file is missing from the package."
        }
        $signature = Get-AuthenticodeSignature -FilePath $path
        if (-not $signature.SignerCertificate -or $signature.SignerCertificate.Thumbprint -ne $certificate.Thumbprint) {
            throw "$file is not signed with coroomvhid.cer ($($signature.StatusMessage)). Not installing."
        }
    }
    return $certificate
}

function Invoke-PnpUtil {
    param(
        [Parameter(Mandatory)] [string[]] $Arguments,
        [int[]] $AlsoAccept = @()
    )
    & pnputil.exe @Arguments | Out-Host
    $code = $LASTEXITCODE
    if ($code -ne 0 -and $code -ne 3010 -and $AlsoAccept -notcontains $code) {
        throw "pnputil $($Arguments -join ' ') ended with code $code."
    }
    return $code
}
