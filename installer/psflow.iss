[Setup]
AppId={{6D078C5F-B7B7-4AB6-839F-446491A27B5B}
AppName=PSFlow
AppVersion={#AppVersion}
AppPublisher=PSFlow
AppPublisherURL=https://github.com/lippdev/PSFlow
AppSupportURL=https://github.com/lippdev/PSFlow/issues
DefaultDirName={localappdata}\Programs\PSFlow
DefaultGroupName=PSFlow
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
UninstallDisplayIcon={app}\psflow.exe
SetupIconFile=..\assets\PSFlow.ico
VersionInfoVersion={#FileVersion}
VersionInfoProductTextVersion={#AppVersion}
OutputDir={#OutputDir}
OutputBaseFilename=PSFlow-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\PSFlow"; Filename: "{app}\psflow.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\psflow.exe"; WorkingDir: "{app}"; Flags: nowait; Check: ShouldLaunch

[Code]
function ShouldLaunch: Boolean;
begin
  Result := (not WizardSilent) or (ExpandConstant('{param:PSFlowRelaunch|0}') = '1');
end;
