; Inno Setup script for window-move x64
; Build: iscc /DMyAppVersion=0.1.0 /DSourceDir=target\x86_64-pc-windows-msvc\release packaging\window-move-x64.iss
#define MyAppName "Window Move"
#ifndef MyAppVersion
#define MyAppVersion "0.1.0"
#endif
#ifndef SourceDir
#define SourceDir "target\x86_64-pc-windows-msvc\release"
#endif
#ifndef OutDir
#define OutDir "..\release"
#endif

[Setup]
AppId={{8F3D8C44-5B1E-4C7A-9F2B-0D1E5A6B7C8D}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher="window-move contributors"
DefaultDirName={autopf}\Window Move
DisableProgramGroupPage=yes
OutputDir={#OutDir}
OutputBaseFilename=window-move-{#MyAppVersion}-x64-setup
SetupIconFile=..\assets\window-move.ico
UninstallDisplayIcon={app}\window-move.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible and not arm64
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#SourceDir}\window-move.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\window-move.exe"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\window-move.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\window-move.exe"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
