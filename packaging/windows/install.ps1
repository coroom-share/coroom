[CmdletBinding()]
param(
    [string] $Zip,
    [string] $Version = '',
    [string] $From
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
$ProgressPreference = 'SilentlyContinue'

$target = Join-Path $env:LOCALAPPDATA 'Programs\Coroom'
$staging = "$target.new"
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Coroom.lnk'
$uninstallKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Coroom'

function Exit-Install([string] $Message) {
    throw "Coroom was not installed: $Message"
}

function Get-Quoted([string] $Text) {
    return "'" + $Text.Replace("'", "''") + "'"
}

function Get-ZipVersion([string] $Path) {
    $match = [regex]::Match((Split-Path $Path -Leaf), '^coroom-(\d+\.\d+\.\d+)-windows-x64\.zip$')
    if (-not $match.Success) {
        Exit-Install "'$Path' is not a Coroom release zip (coroom-X.Y.Z-windows-x64.zip)."
    }
    return $match.Groups[1].Value
}

function Get-ExpectedHash([string] $Sums, [string] $Name) {
    foreach ($line in Get-Content $Sums) {
        $parts = $line -split '\s+\*?', 2
        if ($parts.Count -eq 2 -and $parts[1].Trim() -eq $Name) {
            return $parts[0].ToLowerInvariant()
        }
    }
    Exit-Install "SHA256SUMS does not list $Name. Download both files from the same release."
}

function Confirm-Hash([string] $Path, [string] $Sums) {
    $expected = Get-ExpectedHash $Sums (Split-Path $Path -Leaf)
    $actual = (Get-FileHash $Path -Algorithm SHA256).Hash.ToLowerInvariant()
    if ($actual -ne $expected) {
        Exit-Install "the SHA-256 of $(Split-Path $Path -Leaf) does not match SHA256SUMS. Download it again."
    }
    Write-Host 'Checksum verified against SHA256SUMS.'
}

function Save-Release([string] $Base, [string] $Name, [string] $Folder) {
    $path = Join-Path $Folder $Name
    try {
        Invoke-WebRequest -Uri "$Base/$Name" -OutFile $path -UseBasicParsing
    }
    catch {
        Exit-Install "could not download $Base/$Name ($($_.Exception.Message)). Check the connection, or download the zip and SHA256SUMS and run this script with -Zip."
    }
    return $path
}

function Assert-NotRunning {
    $running = Get-Process -Name coroom -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($target, [StringComparison]::OrdinalIgnoreCase) }
    if ($running) {
        Exit-Install 'Coroom is running. Close it (also from the notification area) and run this again.'
    }
}

function Install-Release([string] $Path) {
    Remove-Item $staging -Recurse -Force -ErrorAction SilentlyContinue
    Expand-Archive -Path $Path -DestinationPath $staging -Force
    Get-ChildItem $staging -Recurse -File | Unblock-File
    if (-not (Test-Path (Join-Path $staging 'coroom.exe'))) {
        Remove-Item $staging -Recurse -Force
        Exit-Install "the zip has no coroom.exe. Download it again."
    }
    Assert-NotRunning
    if (Test-Path $target) {
        try {
            Remove-Item $target -Recurse -Force
        }
        catch {
            Remove-Item $staging -Recurse -Force -ErrorAction SilentlyContinue
            Exit-Install "could not replace $target ($($_.Exception.Message)). Close Coroom and run this again."
        }
    }
    Move-Item $staging $target
}

function Register-Install([string] $InstalledVersion) {
    $exe = Join-Path $target 'coroom.exe'
    $shell = New-Object -ComObject WScript.Shell
    $link = $shell.CreateShortcut($shortcut)
    $link.TargetPath = $exe
    $link.WorkingDirectory = $target
    $link.IconLocation = "$exe,0"
    $link.Description = 'Coroom'
    $link.Save()

    $uninstall = @"
`$ErrorActionPreference = 'Stop'
if (Get-Process -Name coroom -ErrorAction SilentlyContinue | Where-Object { `$_.Path -like $(Get-Quoted "$target\*") }) {
    Write-Host 'Close Coroom first, then uninstall it again.'
    exit 1
}
Remove-Item -LiteralPath $(Get-Quoted $target) -Recurse -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $(Get-Quoted $shortcut) -Force -ErrorAction SilentlyContinue
Remove-Item -LiteralPath $(Get-Quoted $uninstallKey) -Recurse -Force
"@
    $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($uninstall))
    New-Item -Path $uninstallKey -Force | Out-Null
    $values = @{
        DisplayName     = 'Coroom'
        DisplayVersion  = $InstalledVersion
        Publisher       = 'Coroom'
        DisplayIcon     = "$exe,0"
        InstallLocation = $target
        UninstallString = "powershell.exe -NoProfile -ExecutionPolicy Bypass -EncodedCommand $encoded"
    }
    foreach ($entry in $values.GetEnumerator()) {
        New-ItemProperty -Path $uninstallKey -Name $entry.Key -Value $entry.Value -PropertyType String -Force | Out-Null
    }
    foreach ($flag in 'NoModify', 'NoRepair') {
        New-ItemProperty -Path $uninstallKey -Name $flag -Value 1 -PropertyType DWord -Force | Out-Null
    }
}

if (-not [Environment]::Is64BitOperatingSystem) {
    Exit-Install 'Coroom needs 64-bit Windows.'
}
Assert-NotRunning

$temp = Join-Path ([IO.Path]::GetTempPath()) "coroom-install-$PID"
New-Item -ItemType Directory -Force -Path $temp | Out-Null
try {
    if ($Zip) {
        if (-not (Test-Path -LiteralPath $Zip -PathType Leaf)) {
            Exit-Install "$Zip does not exist. Pass the path of a downloaded coroom-X.Y.Z-windows-x64.zip."
        }
        $Zip = (Resolve-Path -LiteralPath $Zip).Path
        $Version = Get-ZipVersion $Zip
        $sums = Join-Path (Split-Path $Zip -Parent) 'SHA256SUMS'
        if (Test-Path $sums) {
            Confirm-Hash $Zip $sums
        }
        else {
            Write-Warning 'No SHA256SUMS next to the zip: its checksum is not verified.'
        }
    }
    else {
        if (-not $Version) {
            Exit-Install 'no version given. Use the one-line command from the release notes, or pass -Zip with a downloaded release zip.'
        }
        if (-not $From) {
            $From = "https://github.com/coroom-share/coroom/releases/download/v$Version"
        }
        Write-Host "Downloading Coroom $Version"
        $Zip = Save-Release -Base $From -Name "coroom-$Version-windows-x64.zip" -Folder $temp
        Confirm-Hash $Zip (Save-Release -Base $From -Name 'SHA256SUMS' -Folder $temp)
    }
    Install-Release $Zip
    Register-Install $Version
}
finally {
    Remove-Item $temp -Recurse -Force -ErrorAction SilentlyContinue
}
Write-Host "Coroom $Version is installed in $target. Open it from the Start menu." -ForegroundColor Green
