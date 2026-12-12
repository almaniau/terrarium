# Exports every Aseprite source in assets/art to the sheet and manifest the
# game builds in (<slug>.png and <slug>.ron), with scripts/art/export.lua.
# Run it after editing any .aseprite file; `cargo test` fails until you do.
#
#   .\scripts\export-art.ps1 [-Aseprite C:\path\to\aseprite.exe]
#
# Aseprite comes from -Aseprite, else $env:ASEPRITE, else the local build.
param(
    [string]$Aseprite = $(if ($env:ASEPRITE) { $env:ASEPRITE } else { 'C:\deps\aseprite\build\bin\aseprite.exe' })
)
$ErrorActionPreference = 'Stop'
if (-not (Test-Path $Aseprite)) { throw "Aseprite not found at $Aseprite (pass -Aseprite or set `$env:ASEPRITE)" }
$root = Split-Path -Parent $PSScriptRoot
$art = Join-Path $root 'assets\art'
$lua = Join-Path $PSScriptRoot 'art\export.lua'
$sources = @(Get-ChildItem -Path $art -Filter '*.aseprite' -File -ErrorAction SilentlyContinue)
if ($sources.Count -eq 0) { Write-Output "no .aseprite files in $art"; exit 0 }
foreach ($src in $sources) {
    $png = [IO.Path]::ChangeExtension($src.FullName, '.png')
    $ron = [IO.Path]::ChangeExtension($src.FullName, '.ron')
    # Piped, so PowerShell waits for Aseprite (a GUI program) and gets its exit code.
    & $Aseprite -b --script-param "src=$($src.FullName)" --script-param "png=$png" --script-param "ron=$ron" --script $lua | Out-Host
    if ($LASTEXITCODE -ne 0) { throw "export failed for $($src.Name)" }
}
Write-Output "A new family also needs a line in EMBEDDED in crates/terrarium/src/art/assets.rs."
