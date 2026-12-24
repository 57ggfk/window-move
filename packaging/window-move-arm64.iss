; Inno Setup script for window-move arm64 (native ARM64 payload)
; Bootstrap: explicit x86 installer (SetupArchitecture=x86). Windows 10 ARM provides
; x86 emulation only (no x64 emulation), so an x64 bootstrap cannot run there.
; Build: iscc /DMyAppVersion=0.1.0 /DSourceDir=target\aarch64-pc-windows-msvc\release /DOutDir=target\release-artifacts\arm64 packaging\window-move-arm64.iss
#define MyAppName "Window Move"
#ifndef MyAppVersion
#define MyAppVersion "0.1.0"
#endif
#ifndef SourceDir
#define SourceDir "target\aarch64-pc-windows-msvc\release"
#endif
#ifndef OutDir
#define OutDir "..\release"
#endif

[Setup]
AppId={{8F3D8C44-5B1E-4C7A-9F2B-0D1E5A6B7C8E}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher="window-move contributors"
DefaultDirName={autopf}\Window Move
DisableProgramGroupPage=yes
OutputDir={#OutDir}
OutputBaseFilename=window-move-{#MyAppVersion}-arm64-setup
SetupIconFile=..\assets\window-move.ico
UninstallDisplayIcon={app}\window-move.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=arm64
ArchitecturesInstallIn64BitMode=arm64
SetupArchitecture=x86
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
