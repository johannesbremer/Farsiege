; The game replaces its own executable, so install in a user-writable directory.
[Setup]
AppId=io.github.johannesbremer.riftward
AppName=Farsiege
AppVersion={#GameVersion}
VersionInfoVersion={#GameVersion}
ArchitecturesAllowed=x64compatible
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\Farsiege
UsePreviousAppDir=no
DisableWelcomePage=yes
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=no
DisableFinishedPage=yes
WizardStyle=modern
SetupIconFile={#Stage}\Farsiege.ico
UninstallDisplayIcon={app}\Farsiege.exe
OutputDir=..\dist
OutputBaseFilename=Farsiege-windows-x86_64-Setup
Compression=lzma2/fast

[Messages]
ButtonInstall=&Install and play

[Files]
Source: "{#Stage}\portable\Farsiege-windows-x86_64.exe"; DestDir: "{app}"; DestName: "Farsiege.exe"

[Icons]
Name: "{userprograms}\Farsiege"; Filename: "{app}\Farsiege.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\Farsiege.exe"; WorkingDir: "{app}"; Flags: nowait skipifsilent
