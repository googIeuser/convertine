param([switch]$SkipBuild)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
Push-Location $root
try {
    if (-not $SkipBuild) {
        & "$PSScriptRoot/build-desktop.ps1" -NoBundle
        python -X utf8 scripts/release_build.py cargo build --release -p convertine-cli
        if ($LASTEXITCODE) { throw 'CLI build failed' }
    }
    python -X utf8 scripts/package_specialty.py
    if ($LASTEXITCODE) { throw 'Photo/CAD runtime build failed' }
    python -X utf8 "$PSScriptRoot/package_portable.py"
    if ($LASTEXITCODE) { throw 'Portable packaging failed' }
} finally { Pop-Location }
