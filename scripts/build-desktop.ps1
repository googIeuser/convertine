param([switch]$DebugBuild,[switch]$NoBundle,[switch]$GuiSmoke,[switch]$SignedUpdates)
$ErrorActionPreference='Stop'
$root=Split-Path $PSScriptRoot -Parent
Push-Location $root
$previous=$env:VITE_GUI_SMOKE
try {
    if ($GuiSmoke) { if (-not $DebugBuild) { throw 'GUI smoke hooks require a debug build' }; $env:VITE_GUI_SMOKE='1' }
    else { $env:VITE_GUI_SMOKE=$null }
    if (-not $DebugBuild -or -not $NoBundle) {
        python -X utf8 scripts/release_build.py cargo build --release -p convertine-cli
        if ($LASTEXITCODE) { throw 'CLI build failed' }
    }
    if (-not $NoBundle) {
        python -X utf8 scripts/package_specialty.py
        if ($LASTEXITCODE) { throw 'Photo/CAD runtime build failed' }
        python -X utf8 scripts/licenses.py
        if ($LASTEXITCODE) { throw 'License inventory failed' }
        python -X utf8 scripts/collect_notices.py
        if ($LASTEXITCODE) { throw 'License notice collection failed' }
    }
    $buildCommand=@('cargo','tauri')
    if ($env:CONVERTINE_TAURI_CLI_JS) {
        $buildCommand=@('node',$env:CONVERTINE_TAURI_CLI_JS)
    }
    $buildArguments=@('build','--target','x86_64-pc-windows-msvc')
    if (-not $NoBundle) {
        $extraConfig=Join-Path $root '.deps/bundle-extra.json'
        $extra=@{bundle=@{resources=@{
            '../target/release/convertine.exe'='cli/convertine.exe'
            '../.deps/specialty/'='specialty/'
            '../scripts/setup-prerequisites.ps1'='setup-prerequisites.ps1'
            '../README.md'='README.md'
            '../README.tr.md'='README.tr.md'
            '../DEPENDENCY_LICENSES.md'='DEPENDENCY_LICENSES.md'
        }}}
        if ($SignedUpdates) {
            if ($DebugBuild -or !$env:CONVERTINE_UPDATER_PUBLIC_KEY -or !$env:TAURI_SIGNING_PRIVATE_KEY) {
                throw 'Signed release requires the updater public and private keys and a release build'
            }
            $extra.bundle.createUpdaterArtifacts=$true
            $extra.plugins=@{updater=@{
                pubkey=$env:CONVERTINE_UPDATER_PUBLIC_KEY
                requireSignedVersion=$true
                endpoints=@('https://github.com/googIeuser/convertine/releases/latest/download/latest.json')
                windows=@{installMode='passive'}
            }}
        }
        $extra=$extra | ConvertTo-Json -Depth 8
        [System.IO.File]::WriteAllText($extraConfig,$extra,[System.Text.UTF8Encoding]::new($false))
        $buildArguments+=@('--config',$extraConfig)
    }
    elseif ($SignedUpdates) { throw 'Signed updates require an installer bundle' }
    if ($DebugBuild) { $buildArguments+='--debug' }
    if ($NoBundle) { $buildArguments+='--no-bundle' }
    if ($DebugBuild) {
        $executable=$buildCommand[0]
        $arguments=@($buildCommand[1])+$buildArguments
        & $executable @arguments
    }
    else { python -X utf8 scripts/release_build.py @buildCommand @buildArguments }
    if ($LASTEXITCODE) { throw "Desktop build failed: $LASTEXITCODE" }
    if (-not $DebugBuild) {
        python -X utf8 scripts/release_gate.py --binaries --tree
        if ($LASTEXITCODE) { throw 'Release privacy gate failed' }
        if (-not $NoBundle) {
            python -X utf8 scripts/release_gate.py --installer
            if ($LASTEXITCODE) { throw 'Installer privacy gate failed' }
        }
    }
} finally { $env:VITE_GUI_SMOKE=$previous; Pop-Location }
