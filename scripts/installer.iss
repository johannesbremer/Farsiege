; The game replaces its own executable, so install in a user-writable directory.
[Setup]
AppId=io.github.johannesbremer.riftward
AppName=Riftward
AppVersion={#GameVersion}
VersionInfoVersion={#GameVersion}
ArchitecturesAllowed=x64compatible
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Riftward
UsePreviousAppDir=no
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=no
DisableFinishedPage=yes
WizardStyle=modern
SetupIconFile={#Stage}\Riftward.ico
UninstallDisplayIcon={app}\Riftward.exe
OutputDir=..\dist
OutputBaseFilename=Riftward-windows-x86_64-Setup
Compression=lzma2/fast

[Messages]
ButtonInstall=&Install and play

[Files]
Source: "{#Stage}\portable\Riftward-windows-x86_64.exe"; DestDir: "{app}"; DestName: "Riftward.exe"

[Icons]
Name: "{userprograms}\Riftward"; Filename: "{app}\Riftward.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\Riftward.exe"; WorkingDir: "{app}"; Flags: nowait skipifsilent
