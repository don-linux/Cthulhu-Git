#ifndef AppVersion
  #error Falta /DAppVersion
#endif
#ifndef Payload
  #error Falta /DPayload
#endif
[Setup]
AppId={{586A23B1-DB1A-4D89-8AD7-152384E6B801}
AppName=Cthulhu Git
AppVersion={#AppVersion}
AppPublisher=don-linux
AppPublisherURL=https://github.com/don-linux/Cthulhu-Git
DefaultDirName={autopf}\Cthulhu Git
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir=..\..\dist
OutputBaseFilename=cthulhu-git-windows-setup
UninstallDisplayIcon={app}\cthulhu-git.exe
[Files]
Source: "{#Payload}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs
[Icons]
Name: "{autoprograms}\Cthulhu Git"; Filename: "{app}\cthulhu-git.exe"
[Run]
Filename: "{app}\cthulhu-git.exe"; Description: "Cthulhu Git"; Flags: nowait postinstall skipifsilent
