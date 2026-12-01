param([switch]$LibreOffice)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

if ($LibreOffice) {
    if (Test-Path -LiteralPath (Join-Path $env:ProgramW6432 'LibreOffice/program/soffice.exe')) {
        exit 0
    }
    $installer = Join-Path ([System.IO.Path]::GetTempPath()) ("convertine-office-" + [guid]::NewGuid() + ".msi")
    $digest = '0E6918C273EABBDBBD800EE0DACBBF130A14C13C2E4CEC861B06DD59E015BF94'
    try {
        try {
            $url = 'https://download.documentfoundation.org/libreoffice/stable/26.8.3/win/x86_64/LibreOffice_26.8.3_Win_x86-64.msi'
            Invoke-WebRequest -UseBasicParsing $url -OutFile $installer -TimeoutSec 600
        } catch {
            $url = 'https://downloadarchive.documentfoundation.org/libreoffice/old/26.8.3.1/win/x86_64/LibreOffice_26.8.3.1_Win_x86-64.msi'
            Invoke-WebRequest -UseBasicParsing $url -OutFile $installer -TimeoutSec 600
        }
        if ((Get-FileHash -LiteralPath $installer).Hash -ne $digest) {
            throw 'LibreOffice installer SHA-256 mismatch'
        }
        $arguments = @('/i', ('"' + $installer + '"'), '/quiet', '/norestart')
        $result = Start-Process -FilePath "$env:SystemRoot\System32\msiexec.exe" -ArgumentList $arguments -Verb RunAs -Wait -PassThru -WindowStyle Hidden
        exit $result.ExitCode
    } finally { Remove-Item -LiteralPath $installer -Force -ErrorAction SilentlyContinue }
}
$runtimePath = 'SOFTWARE\Microsoft\VisualStudio\14.0\VC\Runtimes\x64'
foreach ($view in 'Registry64', 'Registry32') {
    $machine = [Microsoft.Win32.RegistryKey]::OpenBaseKey('LocalMachine', $view)
    try {
        $runtime = $machine.OpenSubKey($runtimePath)
        if ($runtime) {
            try {
                $version = [string]$runtime.GetValue('Version')
                if ($runtime.GetValue('Installed') -eq 1 -and $version -match '^v?(\d+\.\d+\.\d+(?:\.\d+)?)$' -and [version]$Matches[1] -ge [version]'14.44.35207') {
                    exit 0
                }
            } finally { $runtime.Dispose() }
        }
    } finally { $machine.Dispose() }
}
$installer = Join-Path ([System.IO.Path]::GetTempPath()) ("convertine-vcredist-" + [guid]::NewGuid() + ".exe")
$digest = '9C02C9ED120F671B900E6B9471D890E3B2414117A7E53F4AE2E855466FA2B7C9'
try {
    $url = "https://download.visualstudio.microsoft.com/download/pr/78d061c5-9ef3-42ab-98ed-3309d1095dc4/$digest/VC_redist.x64.exe"
    Invoke-WebRequest -UseBasicParsing $url -OutFile $installer -TimeoutSec 90
    if ((Get-FileHash -LiteralPath $installer).Hash -ne $digest) {
        throw 'Visual C++ redistributable SHA-256 mismatch'
    }
    $result = Start-Process -FilePath $installer -ArgumentList '/install','/quiet','/norestart' -Wait -PassThru -WindowStyle Hidden
    exit $result.ExitCode
} finally {
    Remove-Item -LiteralPath $installer -Force -ErrorAction SilentlyContinue
}
