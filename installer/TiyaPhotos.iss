; Tiya Photos Windows x64 Installer (Inno Setup 6+)
; Produces TiyaPhotos-Setup-x64.exe with Start Menu shortcuts, optional Desktop icon, and Uninstaller.

#define MyAppName "Tiya Photos"
#define MyAppVersion "0.1.1"
#define MyAppPublisher "Rituraj"
#define MyAppURL "https://github.com/jcksprwx/TiyaPhotos"
#define MyAppExeName "TiyaPhotos.exe"

#ifndef MyOutputName
  #define MyOutputName "TiyaPhotos-Setup-x64"
#endif
#ifndef MyExeSource
  #define MyExeSource "..\target\release\TiyaPhotos.exe"
#endif

[Setup]
AppId={{8D6B2A1E-9C4F-4E3B-A7D1-TIYAPHOTOS01}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppCopyright=Copyright (C) Rituraj
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
CloseApplications=yes
RestartApplications=yes
DefaultDirName={autopf}\{#MyAppPublisher}\{#MyAppName}
DefaultGroupName={#MyAppName}
AllowNoIcons=yes
OutputDir=..\dist
OutputBaseFilename={#MyOutputName}
SetupIconFile=..\assets\icons\tiya-icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible arm64
ArchitecturesInstallIn64BitMode=x64compatible arm64
PrivilegesRequired=lowest

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#MyExeSource}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\assets\icons\tiya-icon.ico"; DestDir: "{app}\assets\icons"; Flags: ignoreversion
Source: "..\assets\logos\tiya-logo.png"; DestDir: "{app}\assets\logos"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\icons\tiya-icon.ico"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\assets\icons\tiya-icon.ico"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--register"; Flags: runhidden waituntilterminated
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--unregister"; Flags: runhidden waituntilterminated; RunOnceId: "UnregisterTiyaPhotos"
