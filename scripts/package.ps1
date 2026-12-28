[CmdletBinding()]
param([switch]$SmokeTest)
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
try {
    $compiler = Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'
    if (!(Test-Path $compiler)) { $compiler = (Get-Command ISCC.exe -ErrorAction Stop).Source }
    & $compiler 'packaging\VAY.iss'
    if ($LASTEXITCODE -ne 0) { throw 'Inno Setup compilation failed' }
    if ($SmokeTest) {
        if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Run the installer smoke test in disposable CI only.' }
        $target = Join-Path $env:RUNNER_TEMP ("vay-" + [guid]::NewGuid().ToString())
        $installer = (Resolve-Path 'dist\VAY-Engine-1.2.0-alpha.1-Setup.exe').Path
        $options = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /SP- /DIR="' + $target + '"'
        $setup = Start-Process -FilePath $installer -ArgumentList $options -Wait -PassThru
        if ($setup.ExitCode -ne 0) { throw "Setup returned $($setup.ExitCode)" }
        try {
            if (!(Test-Path (Join-Path $target 'Guide.md'))) { throw 'Missing guide' }
            $check = Start-Process -FilePath (Join-Path $target 'vay-engine.exe') -ArgumentList '--self-test' -Wait -PassThru
            if ($check.ExitCode -ne 0) { throw 'Installed engine self-test failed' }
        } finally {
            $remove = Start-Process -FilePath (Join-Path $target 'unins000.exe') -ArgumentList '/VERYSILENT /NORESTART' -Wait -PassThru
            if ($remove.ExitCode -ne 0 -or (Test-Path (Join-Path $target 'vay-engine.exe'))) { throw 'Uninstall check failed' }
        }
    }
} finally {
    Pop-Location
}
