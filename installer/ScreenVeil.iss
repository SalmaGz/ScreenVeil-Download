; ScreenVeil — Inno Setup script
;
; Build with:  tools\build-installer.ps1   (builds the app with Cargo, then runs ISCC)
; or directly: ISCC.exe /DAppVersion=0.1.0 /DAppNumericVersion=0.1.0.0 installer\ScreenVeil.iss
;
; Installs per-user by default (no administrator prompt) into %LOCALAPPDATA%\Programs\ScreenVeil,
; with an option to install for all users. ScreenVeil is a single native .exe: nothing else is needed.

#ifndef AppVersion
  #define AppVersion "0.1.0"
#endif
#ifndef AppNumericVersion
  #define AppNumericVersion "0.1.0.0"
#endif
#ifndef PublishDir
  #define PublishDir "..\artifacts\publish\win-x64"
#endif
#ifndef OutputDir
  #define OutputDir "..\artifacts\installer"
#endif

#define AppName "ScreenVeil"
#define AppExe "ScreenVeil.exe"

[Setup]
AppId={{8C2F4E61-7B9A-4D3C-9E15-2A6F0B7D4C91}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=ScreenVeil
AppComments=Your screen. Your space. Your privacy.
AppCopyright=Copyright (c) 2026 ScreenVeil
VersionInfoVersion={#AppNumericVersion}
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} Setup
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=commandline dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
OutputDir={#OutputDir}
OutputBaseFilename=ScreenVeil-Setup-{#AppVersion}
SetupIconFile=..\crates\screenveil\res\ScreenVeil.ico
UninstallDisplayIcon={app}\{#AppExe}
UninstallDisplayName={#AppName}
WizardStyle=modern
WizardImageFile=..\assets\branding\wizard-large-100.bmp,..\assets\branding\wizard-large-200.bmp
WizardSmallImageFile=..\assets\branding\wizard-small-100.bmp,..\assets\branding\wizard-small-200.bmp
Compression=lzma2/max
SolidCompression=yes
; Matches MUTEX_NAME in crates/screenveil/src/main.rs so setup can ask the user to close a running copy.
AppMutex=ScreenVeil.SingleInstance.5B8E2C1A
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#PublishDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; Comment: "Your digital privacy curtain"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon; Comment: "Your digital privacy curtain"

[Run]
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
Type: filesandordirs; Name: "{app}"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: string;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    { Remove the optional "Start with Windows" entry the app may have created. }
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'ScreenVeil');

    { Scenes and settings are kept unless the user asks to remove them. }
    DataDir := ExpandConstant('{userappdata}\ScreenVeil');
    if DirExists(DataDir) and (not UninstallSilent) then
      if MsgBox('Also remove your ScreenVeil scenes, settings and activity history from this PC?',
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        DelTree(DataDir, True, True, True);
  end;
end;
