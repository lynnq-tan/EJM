; Instalador Windows do EJM.
; Porte de empacotamento mantido por Lynnq-tan a partir do EJM original de
; Mateus Iuri Rocha. Este instalador não altera regras de negócio do programa.

#ifndef AppVersion
  #define AppVersion "0.3.0"
#endif

[Setup]
AppId={{E5813434-E273-4156-919E-CB97C672A670}}
AppName=EJM
AppVersion={#AppVersion}
AppPublisher=Empresa Júnior da Fatec de Capão Bonito
DefaultDirName={localappdata}\Programs\EJM
DefaultGroupName=EJM
PrivilegesRequired=lowest
OutputDir=..\..\dist\installer
OutputBaseFilename=EJM-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Tasks]
Name: "desktopicon"; Description: "Criar atalho na área de trabalho"; Flags: unchecked

[Files]
Source: "..\..\dist\app\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\EJM"; Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File ""{app}\EJM.ps1"""; WorkingDir: "{app}"; IconFilename: "{app}\ejm-frontend.exe"
Name: "{autodesktop}\EJM"; Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File ""{app}\EJM.ps1"""; WorkingDir: "{app}"; IconFilename: "{app}\ejm-frontend.exe"; Tasks: desktopicon

[Run]
Filename: "{sys}\WindowsPowerShell\v1.0\powershell.exe"; Parameters: "-NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File ""{app}\EJM.ps1"""; Description: "Abrir o EJM"; Flags: nowait postinstall skipifsilent
