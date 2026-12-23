# Installs the program without a window, starts it hidden, and removes it.
# For CI: it uses the real folder of the program.
$ErrorActionPreference = 'Stop'
$setup = Get-ChildItem "$PSScriptRoot/../../target/release/bundle/nsis/*-setup.exe"
if (@($setup).Count -ne 1) { throw "expected one installer, found $(@($setup).Count)" }

$folder = Join-Path $env:LOCALAPPDATA 'PASTAL'
$process = Start-Process $setup.FullName '/S' -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "the installer ended with $($process.ExitCode)" }
foreach ($name in 'pastal-app.exe', 'THIRD-PARTY-NOTICES.txt', 'LICENSE.txt') {
    if (-not (Test-Path (Join-Path $folder $name))) { throw "$name was not installed" }
}

$process = Start-Process (Join-Path $folder 'pastal-app.exe') '--smoke-test' -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "the program ended with $($process.ExitCode)" }

$process = Start-Process (Join-Path $folder 'uninstall.exe') '/S' -Wait -PassThru
if ($process.ExitCode -ne 0) { throw "the uninstaller ended with $($process.ExitCode)" }
# The uninstaller continues in a copy of itself.
for ($i = 0; $i -lt 60 -and (Test-Path (Join-Path $folder 'pastal-app.exe')); $i++) {
    Start-Sleep -Milliseconds 500
}
if (Test-Path (Join-Path $folder 'pastal-app.exe')) { throw 'the program was not removed' }
'installed, started and removed'
