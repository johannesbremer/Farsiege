param([switch]$TestRender, [switch]$TestUpdater)

$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
$triple = 'x86_64-pc-windows-msvc'
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
$kits = "${env:ProgramFiles(x86)}\Windows Kits\10\bin"
$rc = Get-ChildItem "$kits\*\x64\rc.exe" |
    Sort-Object { [version]$_.Directory.Parent.Name } -Descending | Select-Object -First 1
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$dumpbin = & $vswhere -latest -products '*' -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 `
    -find 'VC\Tools\MSVC\*\bin\Hostx64\x64\dumpbin.exe' | Select-Object -First 1
if (!$rc -or !$dumpbin) { throw 'Install the Windows SDK and Visual Studio C++ Build Tools.' }

# The resource goes into the final executable only. Use a fresh path so Cargo
# relinks it even if only the icon or the package version has changed.
$stage = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) "farsiege-$([guid]::NewGuid())")
$previousFlags = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS
try {
    # One 256x256 PNG in a standard ICO directory. Zero denotes a 256px dimension.
    $png = [IO.File]::ReadAllBytes((Resolve-Path 'assets/farsiege.png').Path)
    $header = [byte[]](0,0,1,0,1,0, 0,0,0,0,1,0,32,0)
    $ico = $header + [BitConverter]::GetBytes($png.Length) + [BitConverter]::GetBytes(22) + $png
    [IO.File]::WriteAllBytes("$stage\Farsiege.ico", $ico)
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Could not read the app version' }
    $version = ($metadata.packages | Where-Object name -eq 'farsiege').version
    if ($env:RIFTWARD_UPDATE_VERSION) { $version = $env:RIFTWARD_UPDATE_VERSION }
    $numbers = $version.Replace('.', ',')
    @"
1 ICON "Farsiege.ico"
1 VERSIONINFO
FILEVERSION $numbers,0
PRODUCTVERSION $numbers,0
FILEOS 0x40004
FILETYPE 1
BEGIN
    BLOCK "StringFileInfo"
    BEGIN
        BLOCK "040904B0"
        BEGIN
            VALUE "FileDescription", "Farsiege"
            VALUE "FileVersion", "$version"
            VALUE "ProductName", "Farsiege"
            VALUE "ProductVersion", "$version"
            VALUE "OriginalFilename", "Farsiege-windows-x86_64.exe"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"@ | Set-Content -Encoding ascii -Path "$stage\Farsiege.rc"
    Push-Location $stage
    try {
        & $rc.FullName /nologo /fo Farsiege.res Farsiege.rc
        if ($LASTEXITCODE) { throw 'Resource compilation failed' }
    } finally { Pop-Location }

    # Keep MSVC's runtime inside the portable executable, including native dependencies.
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-Ctarget-feature=+crt-static'
    if ($TestRender -or $TestUpdater) {
        cargo test --locked --release --target $triple -p farsiege --lib updater::tests
        if ($LASTEXITCODE) { throw 'Desktop updater tests failed' }
    }
    cargo rustc --locked --release --target $triple -p farsiege --bin farsiege -- -C "link-arg=$stage\Farsiege.res"
    if ($LASTEXITCODE) { throw 'Windows client build failed' }
    $portable = New-Item -ItemType Directory -Path "$stage\portable"
    $exe = Copy-Item "$target/$triple/release/farsiege.exe" "$portable\Farsiege-windows-x86_64.exe" -PassThru
    if ($exe.VersionInfo.ProductName -ne 'Farsiege') { throw 'Missing executable resources' }
    $imports = & $dumpbin /nologo /dependents $exe.FullName
    if ($LASTEXITCODE -or !($imports -match 'kernel32\.dll') -or ($imports -match '(vcruntime|msvcp|concrt)\d+.*\.dll')) {
        throw "Unexpected MSVC runtime dependencies: $imports"
    }

    # Launch from an empty directory with no assets or DLLs beside the EXE.
    $empty = New-Item -ItemType Directory -Path "$stage\empty"
    $process = Start-Process -FilePath $exe.FullName -ArgumentList '--font-license' `
        -WorkingDirectory $empty -RedirectStandardOutput "$stage\font.txt" -Wait -PassThru
    if ($process.ExitCode -or (Compare-Object (Get-Content assets/fonts/OFL.txt) (Get-Content "$stage\font.txt"))) {
        throw 'Standalone launch or embedded Barlow license check failed'
    }
    if ($TestRender) {
        & "$PSScriptRoot/test-windows-render.ps1" -Executable $exe.FullName
    }
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    Copy-Item $exe.FullName dist/
    $iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
    if (!(Test-Path $iscc)) { $iscc = (Get-Command ISCC.exe).Source }
    & $iscc "/DGameVersion=$version" "/DStage=$($stage.FullName)" 'scripts/installer.iss'
    if ($LASTEXITCODE) { throw 'Windows installer compilation failed' }
} finally {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $previousFlags
    Remove-Item -LiteralPath $stage.FullName -Recurse -Force
}
