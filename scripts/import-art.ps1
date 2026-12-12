# Starts hand-drawn art for families (building kinds or tree species) from
# their current bakes: writes assets/art/<slug>.aseprite with a layer per
# baked layer, a tagged frame per sprite, and the "foot" slice, then exports
# it. The game looks the same until the pixels are edited in Aseprite.
#
#   .\scripts\import-art.ps1 -Family hut, pine [-Force] [-Aseprite C:\path\to\aseprite.exe]
#
# An existing source is never overwritten (it may hold hand edits) unless
# -Force is given.
param(
    [Parameter(Mandatory = $true)][string[]]$Family,
    [switch]$Force,
    [string]$Aseprite = $(if ($env:ASEPRITE) { $env:ASEPRITE } else { 'C:\deps\aseprite\build\bin\aseprite.exe' })
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Aseprite)) { throw "Aseprite not found at $Aseprite (pass -Aseprite or set `$env:ASEPRITE)" }
$root = Split-Path -Parent $PSScriptRoot
$art = Join-Path $root 'assets\art'
New-Item -ItemType Directory -Force -Path $art | Out-Null
$slugs = $Family | ForEach-Object { ($_.ToLower()) -replace ' ', '-' }
foreach ($slug in $slugs) {
    $out = Join-Path $art "$slug.aseprite"
    if ((Test-Path $out) -and -not $Force) { throw "$out exists and may hold hand edits; pass -Force to replace it" }
}
$tmp = Join-Path ([IO.Path]::GetTempPath()) "terrarium-bakes-$PID"
Push-Location $root
try {
    cargo build --release -q -p terrarium
    if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
    & (Join-Path $root 'target\release\terrarium.exe') --export-bakes $tmp @Family
    if ($LASTEXITCODE -ne 0) { throw 'terrarium --export-bakes failed' }
} finally {
    Pop-Location
}
try {
    foreach ($slug in $slugs) {
        $out = Join-Path $art "$slug.aseprite"
        # Piped, so PowerShell waits for Aseprite (a GUI program) and gets its exit code.
        & $Aseprite -b --script-param "dir=$(Join-Path $tmp $slug)" --script-param "out=$out" --script (Join-Path $PSScriptRoot 'art\import.lua') | Out-Host
        if ($LASTEXITCODE -ne 0) { throw "import failed for $slug" }
    }
} finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}
& (Join-Path $PSScriptRoot 'export-art.ps1') -Aseprite $Aseprite
