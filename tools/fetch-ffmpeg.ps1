[CmdletBinding()]
param(
    [switch]$Force,
    [string]$Dest
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Root = Split-Path -Parent $PSScriptRoot
$Lock = Join-Path $Root 'tools/ffmpeg.lock'
if (-not $Dest) { $Dest = Join-Path $Root 'third_party/ffmpeg' }
$Repo = 'BtbN/FFmpeg-Builds'

$Values = @{}
foreach ($line in Get-Content -LiteralPath $Lock -Encoding UTF8) {
    if ($line -match '^\s*([A-Z0-9_]+)=(.*)$') {
        $Values[$Matches[1]] = $Matches[2].Trim()
    }
}
$Version = $Values['FFMPEG_VERSION']
$Tag = $Values['BTBN_TAG']
$File = $Values['WINDOWS_FILE']
$Sha = $Values['WINDOWS_SHA256']
if (-not $Tag -or -not $File -or -not $Sha) {
    Write-Error ("tools/ffmpeg.lock does not pin the Windows build (tag, file and " +
        "SHA-256). Pin it with 'tools/fetch-ffmpeg.sh --pin' from a machine that reaches " +
        "github.com, or use another FFmpeg >= 8.0 build with FFMPEG_INCLUDE_DIR and FFMPEG_LIBS_DIR " +
        "(see README.md, 'FFmpeg').")
}

$Stamp = Join-Path $Dest '.coroom-ffmpeg'
$Want = "$Tag $File $Sha"
if (-not $Force -and (Test-Path -LiteralPath $Stamp) -and
    ((Get-Content -LiteralPath $Stamp -Raw).Trim() -eq $Want)) {
    Write-Host "FFmpeg $Version ($Tag) is already in $Dest."
} else {
    $Work = Join-Path ([System.IO.Path]::GetTempPath()) ("coroom-ffmpeg-" + [guid]::NewGuid())
    New-Item -ItemType Directory -Path $Work | Out-Null
    try {
        $Archive = Join-Path $Work $File
        $Url = "https://github.com/$Repo/releases/download/$Tag/$File"
        Write-Host "Downloading $File ($Tag)…"
        Invoke-WebRequest -Uri $Url -OutFile $Archive -UseBasicParsing
        $Actual = (Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash.ToLowerInvariant()
        if ($Actual -ne $Sha.ToLowerInvariant()) {
            Write-Error "the SHA-256 of $File ($Actual) does not match tools/ffmpeg.lock ($Sha)"
        }
        $Extracted = Join-Path $Work 'x'
        Expand-Archive -LiteralPath $Archive -DestinationPath $Extracted
        $Top = Get-ChildItem -LiteralPath $Extracted -Directory | Select-Object -First 1
        if (-not $Top -or -not (Test-Path -LiteralPath (Join-Path $Top.FullName 'include/libavcodec/avcodec.h'))) {
            Write-Error "$File has no include\libavcodec"
        }
        if (Test-Path -LiteralPath $Dest) { Remove-Item -LiteralPath $Dest -Recurse -Force }
        New-Item -ItemType Directory -Path (Split-Path -Parent $Dest) -Force | Out-Null
        Move-Item -LiteralPath $Top.FullName -Destination $Dest
        Set-Content -LiteralPath $Stamp -Value $Want -Encoding UTF8 -NoNewline
        Write-Host "FFmpeg $Version extracted into $Dest."
    } finally {
        Remove-Item -LiteralPath $Work -Recurse -Force -ErrorAction SilentlyContinue
    }
}

$Exe = Join-Path $Dest 'bin/ffmpeg.exe'
if (Test-Path -LiteralPath $Exe) {
    & $Exe -hide_banner -version | Select-Object -First 1
    Write-Host 'Encoders of interest:'
    & $Exe -hide_banner -encoders | Select-String -Pattern 'vulkan|nvenc|amf|qsv|vaapi|svtav1'
    Write-Host 'Decoders of interest:'
    & $Exe -hide_banner -decoders | Select-String -Pattern 'dav1d|cuvid|qsv'
}
