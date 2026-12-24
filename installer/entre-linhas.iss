#define MyAppName "Entre Linhas"
#ifndef MyAppVersion
  #define MyAppVersion "0.2.3"
#endif
#define MyAppPublisher "Mathias"
#define MyAppExeName "entre-linhas.exe"

[Setup]
AppId={{EBF5B87A-13B7-4E6E-B2CA-2E57E923A540}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={localappdata}\Programs\Entre Linhas
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=Entre-Linhas-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesInstallIn64BitMode=x64
UninstallDisplayName={#MyAppName}
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "brazilianportuguese"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na área de trabalho"; GroupDescription: "Atalhos:"; Flags: unchecked

[Files]
Source: "..\target\release\entre-linhas.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\Boris.ttf"; DestDir: "{app}\assets"; Flags: ignoreversion skipifsourcedoesntexist
Source: "..\assets\Boris.otf"; DestDir: "{app}\assets"; Flags: ignoreversion skipifsourcedoesntexist

[Icons]
Name: "{autoprograms}\Entre Linhas"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\Entre Linhas"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Abrir Entre Linhas"; Flags: postinstall nowait skipifsilent
