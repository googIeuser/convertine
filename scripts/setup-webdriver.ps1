param([string]$Version)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$destination = Join-Path $root '.deps/webdriver'
New-Item -ItemType Directory -Force $destination | Out-Null
if (-not $Version) {
    $runtime = Join-Path ${env:ProgramFiles(x86)} 'Microsoft/EdgeWebView/Application'
    $Version = Get-ChildItem -LiteralPath $runtime -Directory | Where-Object Name -Match '^\d+\.\d+\.\d+\.\d+$' | Sort-Object { [version]$_.Name } -Descending | Select-Object -First 1 -ExpandProperty Name
}
if ($Version -notmatch '^\d+\.\d+\.\d+\.\d+$') { throw 'WebView2 version could not be detected; pass -Version.' }
$archive = Join-Path $destination 'edgedriver.zip'
Invoke-WebRequest "https://msedgedriver.microsoft.com/$Version/edgedriver_win64.zip" -OutFile $archive
Expand-Archive -LiteralPath $archive -DestinationPath $destination -Force
$driver = Join-Path $destination 'msedgedriver.exe'
$signature = Get-AuthenticodeSignature -LiteralPath $driver
if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Subject -notmatch 'Microsoft') { throw 'Microsoft WebDriver signature verification failed' }
& $driver --version
if (-not (Get-Command tauri-driver -ErrorAction SilentlyContinue)) { cargo install tauri-driver --version 2.1.0 --locked; if ($LASTEXITCODE) { throw 'tauri-driver installation failed' } }
python -m pip install --target (Join-Path $root '.deps/python') -r (Join-Path $PSScriptRoot 'requirements-gui.txt')
if ($LASTEXITCODE) { throw 'GUI test dependency installation failed' }
