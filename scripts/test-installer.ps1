# Run only on a clean Windows CI runner. Never replace an existing player installation.
$ErrorActionPreference = 'Stop'
$folder = Join-Path $env:LOCALAPPDATA 'Programs\Farsiege'
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) 'Farsiege.lnk'
$exe = Join-Path $folder 'Farsiege.exe'
if ((Test-Path $folder) -or (Test-Path $shortcut)) { throw 'Expected a clean Windows user profile' }

function Invoke-SilentSetup([string]$Path) {
    $process = Start-Process -FilePath $Path -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART' -PassThru -Wait
    if ($process.ExitCode) { throw "$Path exited with code $($process.ExitCode)" }
}

Invoke-SilentSetup (Resolve-Path 'dist/Farsiege-windows-x86_64-Setup.exe').Path
if ((Get-FileHash $exe).Hash -ne (Get-FileHash 'dist/Farsiege-windows-x86_64.exe').Hash) {
    throw 'Installed binary differs from the portable update'
}
$shell = New-Object -ComObject WScript.Shell
if (!(Test-Path $shortcut) -or $shell.CreateShortcut($shortcut).TargetPath -ne $exe) {
    throw 'Missing or incorrect Start menu shortcut'
}
Invoke-SilentSetup (Join-Path $folder 'unins000.exe')
if ((Test-Path $exe) -or (Test-Path $shortcut)) { throw 'Uninstall left the game or shortcut behind' }
