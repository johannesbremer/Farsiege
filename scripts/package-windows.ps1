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
$stage = New-Item -ItemType Directory -Path (Join-Path ([IO.Path]::GetTempPath()) "riftward-$([guid]::NewGuid())")
$previousFlags = $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS
try {
    # One 256x256 PNG in a standard ICO directory. Zero denotes a 256px dimension.
    $png = [IO.File]::ReadAllBytes((Resolve-Path 'assets/riftward.png').Path)
    $header = [byte[]](0,0,1,0,1,0, 0,0,0,0,1,0,32,0)
    $ico = $header + [BitConverter]::GetBytes($png.Length) + [BitConverter]::GetBytes(22) + $png
    [IO.File]::WriteAllBytes("$stage\Riftward.ico", $ico)
    $metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Could not read the app version' }
    $version = ($metadata.packages | Where-Object name -eq 'riftward').version
    $numbers = $version.Replace('.', ',')
    @"
1 ICON "Riftward.ico"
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
            VALUE "FileDescription", "Riftward"
            VALUE "FileVersion", "$version"
            VALUE "ProductName", "Riftward"
            VALUE "ProductVersion", "$version"
            VALUE "OriginalFilename", "Riftward-windows-x86_64.exe"
        END
    END
    BLOCK "VarFileInfo"
    BEGIN
        VALUE "Translation", 0x409, 1200
    END
END
"@ | Set-Content -Encoding ascii -Path "$stage\Riftward.rc"
    Push-Location $stage
    try {
        & $rc.FullName /nologo /fo Riftward.res Riftward.rc
        if ($LASTEXITCODE) { throw 'Resource compilation failed' }
    } finally { Pop-Location }

    # Keep MSVC's runtime inside the portable executable, including native dependencies.
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = '-Ctarget-feature=+crt-static'
    cargo rustc --locked --release --target $triple -p riftward --bin riftward -- -C "link-arg=$stage\Riftward.res"
    if ($LASTEXITCODE) { throw 'Windows client build failed' }
    $portable = New-Item -ItemType Directory -Path "$stage\portable"
    $exe = Copy-Item "$target/$triple/release/riftward.exe" "$portable\Riftward-windows-x86_64.exe" -PassThru
    if ($exe.VersionInfo.ProductName -ne 'Riftward') { throw 'Missing executable resources' }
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
    New-Item -ItemType Directory -Force -Path dist | Out-Null
    Copy-Item $exe.FullName dist/
} finally {
    $env:CARGO_TARGET_X86_64_PC_WINDOWS_MSVC_RUSTFLAGS = $previousFlags
    Remove-Item -LiteralPath $stage.FullName -Recurse -Force
}
