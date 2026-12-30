param([string]$Executable = "$PSScriptRoot/../dist/Farsiege-windows-x86_64.exe")

$ErrorActionPreference = 'Stop'
$exe = Get-Item -LiteralPath $Executable
$stage = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) "farsiege-render-$([guid]::NewGuid())")
try {
    $empty = New-Item -ItemType Directory -Path "$stage/empty"
    # CI requests the built-in Direct3D software adapter on its GPU-less VM.
    $game = Start-Process -FilePath $exe.FullName -WorkingDirectory $empty -PassThru `
        -ArgumentList '--mute --play --ticks 217 --screenshot match.png' `
        -RedirectStandardOutput "$stage\game.log" -RedirectStandardError "$stage\error.log"
    if (!$game.WaitForExit(480000)) {
        $game.Kill()
        throw 'Timed out waiting for the Capture the Flag match'
    }
    Get-Content "$stage\game.log", "$stage\error.log"
    if ($game.ExitCode) { throw "Windows render failed with exit code $($game.ExitCode)" }
    Add-Type -AssemblyName System.Drawing
    $frame = [System.Drawing.Bitmap]::new("$empty\match.png")
    try {
        if ($frame.Width -ne 1360 -or $frame.Height -ne 800) { throw 'Unexpected frame size' }
        $colors = [Collections.Generic.HashSet[int]]::new()
        for ($y = 0; $y -lt $frame.Height; $y += 32) {
            for ($x = 0; $x -lt $frame.Width; $x += 32) {
                [void]$colors.Add($frame.GetPixel($x, $y).ToArgb())
            }
        }
        if ($colors.Count -lt 32) { throw 'Capture the Flag screenshot looks blank' }
        Write-Host "Verified a 1360x800 Capture the Flag frame with $($colors.Count) sampled colors."
    } finally { $frame.Dispose() }
} finally {
    Remove-Item -LiteralPath $stage.FullName -Recurse -Force
}
