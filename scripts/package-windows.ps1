$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
cargo build --locked --release -p riftward --bin riftward
if ($LASTEXITCODE) { exit $LASTEXITCODE }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$stage = Join-Path $target 'package-windows/Riftward'
New-Item -ItemType Directory -Force -Path $stage,dist | Out-Null
Copy-Item "$target/release/riftward.exe" "$stage/Riftward.exe"
Copy-Item "assets/fonts/OFL.txt" "$stage/Barlow-OFL.txt"
$process = Start-Process -FilePath "$stage/Riftward.exe" -ArgumentList '--help' -Wait -PassThru
if ($process.ExitCode) { throw "Riftward startup failed with exit code $($process.ExitCode)" }
Compress-Archive -Path $stage -DestinationPath 'dist/Riftward-windows-x86_64.zip' -Force
