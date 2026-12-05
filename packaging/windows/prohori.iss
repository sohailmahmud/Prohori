; Prohori installer for Windows 10/11 x64 (Inno Setup 6).
;
; Built by CI (.github/workflows/ci.yml and release.yml):
;   iscc /DAppVersion=0.1.0 /DAppVersionFull=0.1.0+1 /DAppVersionNumeric=0.1.0.1 ^
;        /DAppDir=<flutter Release folder> /O<output dir> packaging\windows\prohori.iss
; Defaults below let it compile locally after `flutter build windows --release`.
;
; The installer only installs and removes the program files. It never touches
; Prohori's data (history, rules) or its quarantine, which stay in the user's
; profile after uninstalling so quarantined items can still be restored.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef AppVersionFull
  #define AppVersionFull AppVersion
#endif
#ifndef AppVersionNumeric
  #define AppVersionNumeric AppVersion + ".0"
#endif
#ifndef AppDir
  #define AppDir "..\..\apps\desktop\build\windows\x64\runner\Release"
#endif

[Setup]
AppId={{4C8D4FA1-914C-4F93-836B-BCFECD651AE9}
AppName=Prohori
AppVersion={#AppVersion}
AppVerName=Prohori {#AppVersion}
AppPublisher=The Prohori Authors
AppPublisherURL=https://github.com/sohailmahmud/Prohori
AppSupportURL=https://github.com/sohailmahmud/Prohori/issues
AppUpdatesURL=https://github.com/sohailmahmud/Prohori/releases
AppCopyright=Copyright (C) 2026 The Prohori Authors
; Per-user install by default (no administrator prompt); the user may choose an
; all-users install in the first dialog, or IT can pass /ALLUSERS or /CURRENTUSER.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
DefaultDirName={autopf}\Prohori
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
LicenseFile=..\..\LICENSE
SetupIconFile=..\..\apps\desktop\windows\runner\resources\app_icon.ico
UninstallDisplayIcon={app}\prohori.exe
UninstallDisplayName=Prohori
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
OutputDir=.
OutputBaseFilename=prohori-{#AppVersion}-windows-x64-setup
; File metadata (SignPath checks product name and version before signing).
VersionInfoVersion={#AppVersionNumeric}
VersionInfoProductVersion={#AppVersionNumeric}
VersionInfoProductTextVersion={#AppVersionFull}
VersionInfoTextVersion={#AppVersionFull}
VersionInfoProductName=Prohori
VersionInfoCompany=The Prohori Authors
VersionInfoDescription=Prohori Setup
VersionInfoCopyright=Copyright (C) 2026 The Prohori Authors

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#AppDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "..\..\NOTICE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Prohori"; Filename: "{app}\prohori.exe"
Name: "{autodesktop}\Prohori"; Filename: "{app}\prohori.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\prohori.exe"; Description: "{cm:LaunchProgram,Prohori}"; Flags: nowait postinstall skipifsilent
