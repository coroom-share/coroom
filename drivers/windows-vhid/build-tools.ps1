Set-StrictMode -Version Latest

$CertificateSubject = 'CN=coroom (driver local)'
$CodeSigningOid = '1.3.6.1.5.5.7.3.3'
$TimestampServers = @(
    'http://timestamp.digicert.com',
    'http://timestamp.sectigo.com',
    'http://timestamp.acs.microsoft.com'
)

function Find-MSBuild {
    $inPath = Get-Command msbuild.exe -ErrorAction SilentlyContinue
    if ($inPath) {
        return $inPath.Source
    }
    $vswhere = Join-Path ${env:ProgramFiles(x86)} 'Microsoft Visual Studio\Installer\vswhere.exe'
    if (Test-Path $vswhere) {
        $found = & $vswhere -latest -products * -requires Microsoft.Component.MSBuild `
            -find 'MSBuild\**\Bin\MSBuild.exe' | Select-Object -First 1
        if ($found) {
            return $found
        }
    }
    throw 'MSBuild not found: install Visual Studio 2022 or 2026 (or its Build Tools) with the WDK, or open the EWDK (LaunchBuildEnv.cmd) and run this script from there.'
}

function Find-KitsRoot {
    if ($env:WDKContentRoot -and (Test-Path $env:WDKContentRoot)) {
        return $env:WDKContentRoot.TrimEnd('\')
    }
    return (Join-Path ${env:ProgramFiles(x86)} 'Windows Kits\10')
}

function Get-KitRoots {
    $roots = @()
    $packages = Join-Path $PSScriptRoot 'packages'
    if (Test-Path $packages) {
        $roots += @(Get-ChildItem $packages -Directory | ForEach-Object { Join-Path $_.FullName 'c' } | Where-Object { Test-Path $_ })
    }
    $roots += Find-KitsRoot
    return $roots
}

function Find-KitTool([string] $Name) {
    $inPath = Get-Command $Name -ErrorAction SilentlyContinue
    if ($inPath) {
        return $inPath.Source
    }
    $hostArch = if ($env:PROCESSOR_ARCHITECTURE -eq 'ARM64') { 'arm64' } else { 'x64' }
    $tool = foreach ($root in Get-KitRoots) {
        foreach ($folder in 'bin', 'tools') {
            foreach ($arch in $hostArch, 'x86') {
                Get-ChildItem (Join-Path $root "$folder\*\$arch\$Name") -ErrorAction SilentlyContinue |
                    Where-Object { $_.Directory.Parent.Name -match '^\d+(\.\d+)+$' }
            }
        }
    }
    $tool = $tool | Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
    if (-not $tool) {
        throw "$Name not found in the WDK or the SDK ($((Get-KitRoots) -join ', '))."
    }
    return $tool.FullName
}

function New-EphemeralCertificate {
    $certificate = New-SelfSignedCertificate -Type CodeSigningCert -Subject $CertificateSubject `
        -FriendlyName 'coroom: gamepad driver signing (deleted when the build ends)' `
        -CertStoreLocation Cert:\CurrentUser\My -KeyAlgorithm RSA -KeyLength 3072 `
        -HashAlgorithm SHA256 -KeyUsage DigitalSignature -KeyExportPolicy NonExportable `
        -NotAfter (Get-Date).AddYears(10)
    $eku = @($certificate.Extensions | Where-Object { $_ -is [Security.Cryptography.X509Certificates.X509EnhancedKeyUsageExtension] })
    $usages = @($eku | ForEach-Object { $_.EnhancedKeyUsages } | ForEach-Object { $_.Value })
    if ($usages.Count -ne 1 -or $usages[0] -ne $CodeSigningOid) {
        Remove-EphemeralCertificate $certificate
        throw "The new certificate has the usages $($usages -join ', ') instead of code signing only."
    }
    return $certificate
}

function Remove-EphemeralCertificate($Certificate) {
    $path = "Cert:\CurrentUser\My\$($Certificate.Thumbprint)"
    if (Test-Path $path) {
        Remove-Item $path -DeleteKey
    }
    if (Test-Path $path) {
        throw "Could not delete the certificate $($Certificate.Thumbprint) from Cert:\CurrentUser\My."
    }
    Write-Host "Certificate $($Certificate.Thumbprint) and its private key deleted."
}

function Invoke-Sign([string] $SignTool, $Certificate, [string] $File) {
    foreach ($server in $TimestampServers) {
        & $SignTool sign /fd SHA256 /sha1 $Certificate.Thumbprint /s My /tr $server /td SHA256 /d 'coroom' $File
        if ($LASTEXITCODE -eq 0) {
            $signature = Get-AuthenticodeSignature -FilePath $File
            if (-not $signature.SignerCertificate -or $signature.SignerCertificate.Thumbprint -ne $Certificate.Thumbprint) {
                throw "$File is not signed with the certificate $($Certificate.Thumbprint)."
            }
            if (-not $signature.TimeStamperCertificate) {
                throw "$File was signed without a timestamp."
            }
            return
        }
        Write-Warning "signtool could not sign $File with the timestamp of $server (code $LASTEXITCODE); trying the next one."
    }
    throw "signtool could not sign $File with any timestamp server."
}
