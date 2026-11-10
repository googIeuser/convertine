$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$deps = Join-Path $root '.deps'
New-Item -ItemType Directory -Force $deps | Out-Null
$archive = Join-Path $deps 'jxl-sys.crate'
Invoke-WebRequest 'https://static.crates.io/crates/jxl-sys/jxl-sys-0.1.12+libjxl-0.12.0.crate' -OutFile $archive
$expected = '53D9DEA46FCFE008171890EA7AE0E0A30343F2907C2288CCDA6A575FF2009C42'
if ((Get-FileHash $archive -Algorithm SHA256).Hash -ne $expected) { throw 'libjxl archive SHA-256 mismatch' }
tar -xzf $archive -C $deps
if ($LASTEXITCODE -ne 0) { throw 'Archive extraction failed' }
$source = Join-Path $deps 'jxl-sys-0.1.12+libjxl-0.12.0/libjxl'
if (-not (Test-Path (Join-Path $deps 'libjxl'))) { Move-Item -LiteralPath $source -Destination (Join-Path $deps 'libjxl') }
Write-Output 'libjxl 0.12.0 source ready; BSD-3-Clause. No GPL Rust wrapper is used.'
