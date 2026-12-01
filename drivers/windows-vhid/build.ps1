[CmdletBinding()]
param(
    [ValidateSet('x64', 'ARM64')]
    [string[]] $Platform = @('x64', 'ARM64'),

    [ValidateSet('Release', 'Debug')]
    [string] $Configuration = 'Release',

    [ValidatePattern('^\d+\.\d+\.\d+$')]
    [string] $Version,

    [switch] $Sign,

    [string] $OutputDir = (Join-Path $PSScriptRoot 'out')
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

. (Join-Path $PSScriptRoot 'build-tools.ps1')

$msbuild = Find-MSBuild
$wdf = foreach ($root in Get-KitRoots) { Get-ChildItem (Join-Path $root 'Include\wdf\umdf\2.31\wdf.h') -ErrorAction SilentlyContinue }
if (-not $wdf) {
    throw "WDK not found (Include\wdf\umdf\2.31\wdf.h) in $((Get-KitRoots) -join ', '). Install it (the same version as the Windows SDK), restore packages.config or use the EWDK."
}
Write-Host "MSBuild: $msbuild"
Write-Host "WDK: $(@($wdf)[0].FullName)"
$infverif = Find-KitTool 'infverif.exe'
$inf2cat = Find-KitTool 'Inf2Cat.exe'
$signtool = if ($Sign) { Find-KitTool 'signtool.exe' } else { $null }

$solution = Join-Path $PSScriptRoot 'coroomvhid.sln'
New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
$msbuildVersion = if ($Version) { "/p:CoroomDriverVersion=$Version.0" } else { '/p:CoroomDriverVersion=' }

$certificate = $null
try {
    if ($Sign) {
        $certificate = New-EphemeralCertificate
        Write-Host "Single-use certificate: $($certificate.Subject), thumbprint $($certificate.Thumbprint)"
    }

    foreach ($arch in $Platform) {
        Write-Host "== Building $Configuration|$arch"
        $vhf = foreach ($root in Get-KitRoots) {
            Get-ChildItem (Join-Path $root "Lib\*\um\$arch\VhfUm.lib") -ErrorAction SilentlyContinue
        }
        $vhf = $vhf | Sort-Object { $_.Directory.Parent.Parent.Name } -Descending | Select-Object -First 1
        if (-not $vhf) {
            throw "VhfUm.lib ($arch) not found in the WDK ($((Get-KitRoots) -join ', '))."
        }
        Write-Host "VHF: $($vhf.FullName)"
        & $msbuild $solution /m /nologo /v:minimal "/p:Configuration=$Configuration" "/p:Platform=$arch" $msbuildVersion "/p:CoroomVhfLibDir=$($vhf.DirectoryName)"
        if ($LASTEXITCODE -ne 0) {
            throw "MSBuild failed for $arch (code $LASTEXITCODE)."
        }

        $built = Join-Path $PSScriptRoot "build\$arch\$Configuration"
        $dll = Join-Path $built 'coroomvhid.dll'
        if (-not (Test-Path $dll)) {
            throw "$dll not found."
        }
        $stamped = Get-ChildItem (Join-Path $PSScriptRoot 'build') -Recurse -Filter coroomvhid.inf |
            Where-Object { $_.FullName -match "\\$arch\\$Configuration\\" -and (Select-String -Path $_.FullName -Pattern '^\s*DriverVer\s*=\s*\d' -Quiet) } |
            Sort-Object LastWriteTime -Descending | Select-Object -First 1
        if (-not $stamped) {
            throw "No coroomvhid.inf with DriverVer for $arch in build\: did stampinf fail?"
        }

        $package = Join-Path $OutputDir $arch
        Remove-Item $package -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force -Path $package | Out-Null
        Copy-Item $dll, $stamped.FullName $package
        Copy-Item (Join-Path $built 'coroomvhid.pdb') $package -ErrorAction SilentlyContinue
        $packageInf = Join-Path $package 'coroomvhid.inf'
        Write-Host "INF: $((Select-String -Path $packageInf -Pattern '^\s*DriverVer').Line.Trim())"
        $umdf = @(Select-String -Path $packageInf -Pattern '^\s*UmdfLibraryVersion\s*=\s*(\S+)' |
            ForEach-Object { $_.Matches[0].Groups[1].Value })
        Write-Host "INF: UmdfLibraryVersion = $($umdf -join ', ')"
        if ($umdf.Count -eq 0 -or ($umdf | Where-Object { $_ -ne '2.31.0' })) {
            throw "The INF asks for UMDF $($umdf -join ', ') and it must be 2.31.0: check UMDF_VERSION_MINOR in coroomvhid.vcxproj."
        }

        & $infverif /v $packageInf
        if ($LASTEXITCODE -ne 0) {
            throw "InfVerif found errors in coroomvhid.inf (code $LASTEXITCODE)."
        }
        & $infverif /w $packageInf | Out-Host
        if ($LASTEXITCODE -ne 0) {
            Write-Warning "InfVerif /w (package isolation) reports warnings (code $LASTEXITCODE); see docs/specs/driver/build.md."
        }

        if ($Sign) {
            Invoke-Sign $signtool $certificate (Join-Path $package 'coroomvhid.dll')
        }

        $staging = Join-Path $PSScriptRoot "build\cat\$arch"
        Remove-Item $staging -Recurse -Force -ErrorAction SilentlyContinue
        New-Item -ItemType Directory -Force -Path $staging | Out-Null
        Copy-Item $packageInf, (Join-Path $package 'coroomvhid.dll') $staging
        $os = if ($arch -eq 'ARM64') { '10_VB_ARM64,10_CO_ARM64,10_NI_ARM64' } else { '10_X64' }
        & $inf2cat "/driver:$staging" "/os:$os" /uselocaltime
        if ($LASTEXITCODE -ne 0) {
            throw "Inf2Cat failed for $arch (code $LASTEXITCODE)."
        }
        Copy-Item (Join-Path $staging 'coroomvhid.cat') $package

        if ($Sign) {
            Invoke-Sign $signtool $certificate (Join-Path $package 'coroomvhid.cat')
            Export-Certificate -Cert $certificate -FilePath (Join-Path $package 'coroomvhid.cer') -Type CERT | Out-Null
        } else {
            Write-Warning "Package $arch is unsigned: Windows does not install it. Use -Sign or the CI package."
        }

        foreach ($file in 'install.ps1', 'uninstall.ps1', 'devices.ps1', 'setupapi.ps1', 'README.md', 'coroom_vhid.h') {
            Copy-Item (Join-Path $PSScriptRoot $file) $package
        }
        Write-Host "Package $arch in $package"
        Get-ChildItem $package | Format-Table Name, Length | Out-Host
    }
} finally {
    if ($certificate) {
        Remove-EphemeralCertificate $certificate
    }
}
