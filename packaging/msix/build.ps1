[CmdletBinding()]
param(
    [switch] $SkipBuild,
    [switch] $TestCertificate,
    [string] $CertificatePath,
    [string] $CertificatePassword = $env:COROOM_MSIX_CERT_PASSWORD,
    [string] $Publisher = 'CN=Coroom',
    [string] $TimestampUrl = 'http://timestamp.digicert.com',
    [string] $OutputDir
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
if (-not $OutputDir) {
    $OutputDir = Join-Path $root 'dist'
}

function Find-SdkTool([string] $Name) {
    $inPath = Get-Command $Name -ErrorAction SilentlyContinue
    if ($inPath) {
        return $inPath.Source
    }
    $programFiles = ${env:ProgramFiles(x86)}
    $tool = $null
    if ($programFiles) {
        $kits = Join-Path $programFiles 'Windows Kits\10\bin'
        $tool = Get-ChildItem (Join-Path $kits "*\x64\$Name") -ErrorAction SilentlyContinue |
            Where-Object { $_.Directory.Parent.Name -match '^\d+(\.\d+)+$' } |
            Sort-Object { [version]$_.Directory.Parent.Name } -Descending |
            Select-Object -First 1
    }
    if (-not $tool) {
        throw "${Name} not found: install the Windows SDK (it comes with Visual Studio 2022 or its Build Tools)."
    }
    return $tool.FullName
}

function Get-WorkspaceVersion {
    $manifest = Get-Content (Join-Path $root 'Cargo.toml') -Raw
    $match = [regex]::Match($manifest, '(?ms)^\[workspace\.package\].*?^version\s*=\s*"(\d+)\.(\d+)\.(\d+)"')
    if (-not $match.Success) {
        throw 'No version in [workspace.package] of Cargo.toml.'
    }
    return '{0}.{1}.{2}' -f $match.Groups[1].Value, $match.Groups[2].Value, $match.Groups[3].Value
}

function Get-TestCertificate {
    $existing = Get-ChildItem Cert:\CurrentUser\My -CodeSigningCert |
        Where-Object { $_.Subject -eq $Publisher -and $_.NotAfter -gt (Get-Date) } |
        Select-Object -First 1
    if ($existing) {
        return $existing
    }
    Write-Host "Creating the test certificate '$Publisher' in Cert:\CurrentUser\My"
    return New-SelfSignedCertificate -Type Custom -Subject $Publisher `
        -KeyUsage DigitalSignature -FriendlyName 'Coroom (test, DO NOT DISTRIBUTE)' `
        -CertStoreLocation Cert:\CurrentUser\My -HashAlgorithm SHA256 `
        -TextExtension @('2.5.29.37={text}1.3.6.1.5.5.7.3.3', '2.5.29.19={text}') `
        -NotAfter (Get-Date).AddYears(2)
}

function Invoke-Checked([string] $Tool, [string[]] $Arguments, [string] $What) {
    & $Tool @Arguments
    if ($LASTEXITCODE -ne 0) {
        throw "$What failed (exit code $LASTEXITCODE)."
    }
}

$version = Get-WorkspaceVersion
Write-Host "Coroom $version"

if (-not $SkipBuild) {
    if (-not (Test-Path (Join-Path $root 'third_party\ffmpeg\bin'))) {
        & (Join-Path $root 'tools\fetch-ffmpeg.ps1')
    }
    Push-Location $root
    try {
        Invoke-Checked 'cargo' @('build', '--release', '--locked', '-p', 'coroom') 'cargo build'
    }
    finally {
        Pop-Location
    }
}

$exe = Join-Path $root 'target\release\coroom.exe'
$ffmpeg = Join-Path $root 'third_party\ffmpeg'
if (-not (Test-Path $exe)) {
    throw "${exe} not found: build first (without -SkipBuild)."
}
$dlls = Get-ChildItem (Join-Path $ffmpeg 'bin') -Filter '*.dll' -ErrorAction SilentlyContinue
if (-not $dlls) {
    throw "No FFmpeg DLLs in $ffmpeg\bin: run tools\fetch-ffmpeg.ps1."
}

New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$name = "coroom-$version-windows-x64"
$stage = Join-Path $OutputDir $name
Remove-Item $stage -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force -Path $stage | Out-Null
$licenses = New-Item -ItemType Directory -Force -Path (Join-Path $stage 'licenses')

Copy-Item $exe $stage
$dlls | Copy-Item -Destination $stage
Copy-Item (Join-Path $ffmpeg 'LICENSE.txt') (Join-Path $licenses 'FFmpeg-LGPL.txt')
Copy-Item (Join-Path $root 'tools\ffmpeg.lock') (Join-Path $licenses 'FFmpeg-source.txt')
@"
Coroom $version for Windows (x64)

Open coroom.exe. The DLLs in this folder are FFmpeg 8.1 under LGPL 2.1 or later, dynamically
linked (you may replace them with another compatible build); their license and origin are in
licenses\. More at https://github.com/coroom-share/coroom
"@ | Set-Content -Encoding utf8 (Join-Path $stage 'README.txt')

$zip = Join-Path $OutputDir "$name.zip"
Remove-Item $zip -Force -ErrorAction SilentlyContinue
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip
Write-Host "Portable: $zip"

$placeholder = "[string] `$Version = ''"
$installer = Get-Content (Join-Path $root 'packaging\windows\install.ps1') -Raw
if (-not $installer.Contains($placeholder)) {
    throw "packaging\windows\install.ps1 has no line $placeholder to set the version in."
}
[IO.File]::WriteAllText((Join-Path $OutputDir 'coroom-install.ps1'), $installer.Replace($placeholder, "[string] `$Version = '$version'"))

$msixDir = Join-Path $OutputDir "$name-msix"
Remove-Item $msixDir -Recurse -Force -ErrorAction SilentlyContinue
Copy-Item $stage $msixDir -Recurse
Copy-Item (Join-Path $PSScriptRoot 'Assets') $msixDir -Recurse
[xml] $appx = Get-Content (Join-Path $PSScriptRoot 'AppxManifest.xml') -Raw
$appx.Package.Identity.Version = "$version.0"
$appx.Package.Identity.Publisher = $Publisher
$appx.Save((Join-Path $msixDir 'AppxManifest.xml'))

$msix = Join-Path $OutputDir "coroom-$version-x64.msix"
Invoke-Checked (Find-SdkTool 'makeappx.exe') @('pack', '/o', '/d', $msixDir, '/p', $msix) 'makeappx'

$cer = Join-Path $OutputDir 'coroom.cer'
if ($TestCertificate) {
    $certificate = Get-TestCertificate
    Export-Certificate -Cert $certificate -FilePath $cer -Type CERT | Out-Null
    Invoke-Checked (Find-SdkTool 'signtool.exe') @('sign', '/fd', 'SHA256', '/sha1', $certificate.Thumbprint, '/s', 'My', $msix) 'signtool'
    Write-Host "MSIX signed with the test certificate; its public part is $cer"
}
elseif ($CertificatePath) {
    $certificate = [Security.Cryptography.X509Certificates.X509Certificate2]::new($CertificatePath, $CertificatePassword)
    if ($certificate.Subject -ne $Publisher) {
        throw "The certificate subject '$($certificate.Subject)' is not the publisher '$Publisher'."
    }
    [IO.File]::WriteAllBytes($cer, $certificate.Export([Security.Cryptography.X509Certificates.X509ContentType]::Cert))
    $arguments = @('sign', '/fd', 'SHA256', '/f', $CertificatePath, '/tr', $TimestampUrl, '/td', 'SHA256')
    if ($CertificatePassword) {
        $arguments += @('/p', $CertificatePassword)
    }
    $arguments += $msix
    Invoke-Checked (Find-SdkTool 'signtool.exe') $arguments 'signtool'
    Write-Host "MSIX signed by $Publisher; its public certificate is $cer"
}
else {
    Write-Warning 'Unsigned MSIX: Windows does not install it (use -TestCertificate or -CertificatePath).'
}
Write-Host "MSIX: $msix"
